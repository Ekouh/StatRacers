//! Race results from any game, brought into one form, and what can be said about one driver from them.
//! A reader only has to fill in `Session`; all counting happens here, the same for every game.
use super::{evidence::evidence, known, laps::{Lap, Run}, Finding};
use crate::{model::{games::Game, racer::Group, value::{Kind, Value}}, storage::clock};
use std::collections::HashMap;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum What { Race, Qualifying, #[default] Practice }

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Driver {
    /// What stays the same when the name changes; the name where the game has nothing better.
    pub id: String,
    pub name: String,
    /// Known to be a person at a PC, not the computer.
    pub human: bool,
    pub car: String,
    /// The class of the car, when several race together.
    pub class: String,
    /// `place` and `grid` are those within the class, and not the same as in the whole field.
    pub in_class: bool,
    pub laps: u32,
    pub best: Option<f64>,
    pub place: Option<u32>,
    pub grid: Option<u32>,
    /// False when the game says the driver did not finish.
    pub finished: bool,
    pub laps_led: Option<u32>,
    pub incidents: Option<f64>,
    /// Contacts, penalties and warnings about the track limits, where the file lists them for everyone.
    pub contacts: Option<f64>,
    pub penalties: Option<f64>,
    pub warnings: Option<f64>,
    /// How many of the laps the game counts as valid; nothing when the file does not say.
    pub valid: Option<u32>,
    /// The average race lap in seconds, where the file has no single laps.
    pub average: Option<f64>,
    /// The driver's rating before the race.
    pub rating: Option<f64>,
    /// The laps as the file has them, until `laps::digest` has worked out `run`.
    pub list: Vec<Lap>,
    pub run: Option<Run>,
    /// Values that hold after the race, such as a rating: the statistic's id or a name, and the value.
    pub after: Vec<(String, f64)>,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Session {
    /// The game's own number for it, so that two files about the same session count once.
    pub id: String,
    pub what: What,
    /// Seconds since 1970.
    pub when: Option<i64>,
    pub track: String,
    /// Length of a lap in kilometers.
    pub length: Option<f64>,
    /// How many took part, when the file lists fewer.
    pub field: Option<u32>,
    /// The average rating of the drivers, when the file lists fewer.
    pub strength: Option<f64>,
    /// The kind of racing, where one game has several, such as oval and road.
    pub discipline: String,
    pub wet: Option<bool>,
    pub drivers: Vec<Driver>,
    /// Who the file says is the person at this PC.
    pub me: Option<String>,
}

/// Someone who appears in the files and could be the person at this PC.
#[derive(Clone, Debug, PartialEq, serde::Serialize)]
pub struct Person { pub id: String, pub name: String, pub sessions: usize, /** The files say so themselves. */ pub me: bool }

/// Everyone who could be meant, the most frequent first. Where the game marks people, the computer's drivers are left out.
pub fn people(sessions: &[Session]) -> Vec<Person> {
    let marked = sessions.iter().flat_map(|s| &s.drivers).any(|d| d.human);
    let mut list: Vec<Person> = Vec::new();
    for s in sessions {
        for d in s.drivers.iter().filter(|d| (d.human || !marked) && !d.id.is_empty()) {
            let me = s.me.as_ref() == Some(&d.id);
            match list.iter_mut().find(|p| p.id == d.id) { Some(p) => { p.sessions += 1; p.me |= me; p.name.clone_from(&d.name); } None => list.push(Person { id: d.id.clone(), name: d.name.clone(), sessions: 1, me }) }
        }
    }
    list.sort_by(|a, b| b.me.cmp(&a.me).then(b.sessions.cmp(&a.sessions)).then_with(|| a.name.cmp(&b.name)));
    list
}

pub fn plural(n: usize, one: &str) -> String { format!("{n} {one}{}", if n == 1 { "" } else { "s" }) }

/// Two files can tell about the same session. The one that knows more drivers is kept.
fn mine<'a>(sessions: &'a [Session], who: &[String]) -> Vec<(&'a Session, &'a Driver)> {
    let mut list: Vec<(&Session, &Driver)> = Vec::new();
    for s in sessions {
        let Some(d) = s.drivers.iter().find(|d| who.contains(&d.id)) else { continue };
        let same = |(o, e): &&mut (&Session, &Driver)| if s.id.is_empty() || o.id.is_empty() {
            // a best lap to the thousandth is as good as a number; without one the time has to match
            (o.what, &o.track, e.laps, e.place, e.best) == (s.what, &s.track, d.laps, d.place, d.best) && (d.best.is_some() || (s.when.is_some() && s.when == o.when))
        } else { o.id == s.id };
        match list.iter_mut().find(same) { Some(old) => if s.drivers.len() > old.0.drivers.len() { *old = (s, d); }, None => list.push((s, d)) }
    }
    list
}

/// Counts everything one driver did, under all the names they use. The notes say what was left out and why.
pub fn tally(game: &Game, sessions: &[Session], who: &[String]) -> (Vec<Finding>, Vec<String>) {
    let mine = mine(sessions, who);
    let field = |s: &Session| s.field.unwrap_or(s.drivers.len() as u32);
    let started: Vec<_> = mine.iter().filter(|(s, d)| s.what == What::Race && (d.laps > 0 || d.place.is_some_and(|_| d.finished))).collect();
    let races: Vec<_> = started.iter().filter(|(s, _)| field(s) > 1).collect();
    let alone = started.len() - races.len();

    let days: Vec<String> = { let mut t: Vec<i64> = mine.iter().filter_map(|(s, _)| s.when).collect(); t.sort_unstable(); [t.first(), t.last()].into_iter().flatten().map(|t| clock::day_of(*t)).collect() };
    let from = match &days[..] { [a, b] if a != b => format!("{}, {a} to {b}", plural(mine.len(), "session")), [a, ..] => format!("{}, {a}", plural(mine.len(), "session")), _ => plural(mine.len(), "session") };
    let mut out: Vec<Finding> = Vec::new();
    let mut add = |id: &str, v: f64| out.extend(known(game, id, Value::Number(v), &from));
    let count = |f: &dyn Fn(&Session, &Driver) -> bool| races.iter().filter(|(s, d)| f(s, d)).count() as f64;
    if !races.is_empty() {
        add("races", races.len() as f64);
        if races.iter().any(|(_, d)| d.place.is_some()) {
            add("wins", count(&|_, d| d.finished && d.place == Some(1)));
            add("podiums", count(&|_, d| d.finished && d.place.is_some_and(|p| p <= 3)));
            add("top-fives", count(&|_, d| d.finished && d.place.is_some_and(|p| p <= 5)));
        }
        if races.iter().any(|(_, d)| d.grid.is_some()) { add("poles", count(&|_, d| d.grid == Some(1))); }
        if races.iter().any(|(s, d)| d.best.is_some() && s.drivers.len() > 1) {
            add("fastest-laps", count(&|s, d| d.best.is_some_and(|b| s.drivers.len() > 1 && s.drivers.iter().all(|o| o.id == d.id || o.class != d.class || o.best.is_none_or(|x| b <= x)))));
        }
        if races.iter().any(|(_, d)| d.laps_led.is_some()) { add("laps-led", races.iter().filter_map(|(_, d)| d.laps_led).map(f64::from).sum()); }
        // counts that belong to all races, or to none: a part of them would look like a cleaner driver
        for (id, of) in [("incidents", (|d: &Driver| d.incidents) as fn(&Driver) -> Option<f64>), ("contacts", |d| d.contacts), ("penalties", |d| d.penalties)] {
            if let Some(n) = races.iter().map(|(_, d)| of(d)).sum::<Option<f64>>() { add(id, n); }
        }
    }
    let laps: u32 = mine.iter().map(|(_, d)| d.laps).sum();
    if laps > 0 { add("laps", f64::from(laps)); }
    if let Some(n) = mine.iter().filter(|(_, d)| d.laps > 0).map(|(_, d)| d.valid).sum::<Option<u32>>().filter(|_| laps > 0) { add("clean-laps", f64::from(n.min(laps))); }
    let (km, unknown) = mine.iter().fold((0.0, 0), |(km, u), (s, d)| match s.length { Some(l) => (km + l * f64::from(d.laps), u), None => (km, u + usize::from(d.laps > 0)) });
    if km > 0.0 && unknown == 0 { add("distance", (km * 10.0).round() / 10.0); }

    // averages and comparisons with the others, for the nine driver statistics
    out.extend(evidence(game, &mine));

    // ratings: the latest race that says something
    let mut after: Vec<(&str, f64, Option<i64>)> = Vec::new();
    for (s, d) in &mine { for (id, v) in &d.after { match after.iter_mut().find(|a| a.0 == id) { Some(a) if a.2 <= s.when => *a = (id, *v, s.when), Some(_) => {} None => after.push((id, *v, s.when)) } } }
    for (id, v, when) in after {
        let note = when.map(|w| format!("After the race on {}", clock::day_of(w))).unwrap_or_default();
        out.push(known(game, id, Value::Number(v), &note).unwrap_or_else(|| Finding { label: id.into(), kind: Kind::Number, value: Some(Value::Number(v)), sure: 100, note, ..Finding::default() }));
    }

    // the car and track driven most
    for (id, pick) in [("favourite-car", (|_: &Session, d: &Driver| d.car.clone()) as fn(&Session, &Driver) -> String), ("favourite-track", |s, _| s.track.clone())] {
        let mut sums: Vec<(String, u32)> = Vec::new();
        for (s, d) in &mine { let name = pick(s, d); if name.is_empty() || d.laps == 0 { continue; } match sums.iter_mut().find(|x| x.0 == name) { Some(x) => x.1 += d.laps, None => sums.push((name, d.laps)) } }
        if let Some((name, n)) = sums.into_iter().max_by_key(|x| x.1) { out.extend(known(game, id, Value::Text(name), &format!("{}, most of all", plural(n as usize, "lap")))); }
    }

    // best lap for each track and car
    let mut best: HashMap<(String, String), (f64, u32, Option<i64>)> = HashMap::new();
    for (s, d) in &mine {
        if s.track.is_empty() { continue; }
        let e = best.entry((s.track.clone(), d.car.clone())).or_insert((f64::MAX, 0, None));
        e.1 += d.laps;
        if let Some(b) = d.best { if b < e.0 { (e.0, e.2) = (b, s.when); } }
    }
    let mut best: Vec<_> = best.into_iter().filter(|(_, b)| b.0 < f64::MAX).collect();
    best.sort_by(|a, b| b.1 .1.cmp(&a.1 .1).then_with(|| a.0.cmp(&b.0)));
    let more = best.len().saturating_sub(RECORDS);
    for ((track, car), (time, _, when)) in best.into_iter().take(RECORDS) { keep_best(&mut out, record(&track, &car, time, when)); }

    let mut notes = Vec::new();
    if !mine.is_empty() { notes.push(format!("Counted from {from}. These are the files on this PC, not your whole career in the game.")); }
    if races.iter().any(|(_, d)| d.in_class) { notes.push("Where several car classes raced together, your places are those in your class.".into()); }
    if alone > 0 { notes.push(format!("{} without opponents {} not counted as a race.", plural(alone, "race"), if alone == 1 { "was" } else { "were" })); }
    if more > 0 { notes.push(format!("Best laps: only the {RECORDS} combinations driven most are listed; {more} more were found.")); }
    (out, notes)
}

/// Best laps are listed for this many combinations of track and car.
pub const RECORDS: usize = 12;

/// Adds a best lap. When two have the same name, only the faster one is left.
pub fn keep_best(list: &mut Vec<Finding>, new: Finding) {
    let time = |f: &Finding| f.value.as_ref().and_then(Value::number).unwrap_or(f64::MAX);
    match list.iter_mut().find(|f| f.group == Group::Record && f.label == new.label) { Some(old) => if time(&new) < time(old) { *old = new; }, None => list.push(new) }
}

/// Track and car in 40 signs. Both are shortened, so that the car never drops out.
fn both(track: &str, car: &str) -> String {
    let short = |s: &str, max: usize| if s.chars().count() <= max { s.to_string() } else { s.chars().take(max - 1).collect::<String>().trim_end().to_string() + "…" };
    if car.is_empty() { return short(track, 40); }
    let (t, c) = (track.chars().count(), car.chars().count());
    if t + c <= 38 { return format!("{track}, {car}"); }
    let car = short(car, 38 - t.min(19));
    let track = short(track, 38 - car.chars().count());
    format!("{track}, {car}")
}

pub fn record(track: &str, car: &str, time: f64, when: Option<i64>) -> Finding {
    Finding { group: Group::Record, label: both(track, car), kind: Kind::Lap, value: Some(Value::Number((time * 1000.0).round() / 1000.0)), sure: 100, note: when.map(|w| format!("Driven on {}", clock::day_of(w))).unwrap_or_default(), ..Finding::default() }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::games::registry;

    fn driver(name: &str, place: u32, laps: u32, best: f64) -> Driver { Driver { id: name.into(), name: name.into(), car: "Porsche".into(), laps, best: Some(best), place: Some(place), finished: true, ..Driver::default() } }
    fn race(when: i64, drivers: Vec<Driver>) -> Session { Session { what: What::Race, when: Some(when), track: "Monza".into(), drivers, ..Session::default() } }
    fn number(f: &[Finding], id: &str) -> Option<f64> { f.iter().find(|x| x.stat.as_deref() == Some(id)).and_then(|x| x.value.as_ref()?.number()) }

    #[test]
    fn only_what_the_files_prove_is_counted() {
        let g = registry().game("rfactor-2").unwrap();
        let mut out = driver("Me", 2, 5, 110.0);
        out.finished = false;
        let sessions = [
            race(1000, vec![driver("Me", 1, 10, 108.5), driver("You", 2, 10, 107.0)]),
            race(2000, vec![driver("You", 1, 10, 109.0), driver("Me", 3, 10, 107.9), driver("Bo", 2, 10, 108.0)]),
            // the same session in a second file
            race(2000, vec![driver("You", 1, 10, 109.0), driver("Me", 3, 10, 107.9), driver("Bo", 2, 10, 108.0)]),
            race(3000, vec![out, driver("You", 1, 12, 106.0)]),
            race(4000, vec![driver("Me", 1, 3, 111.0)]),
        ];
        let (f, notes) = tally(g, &sessions, &["Me".into()]);
        assert_eq!(["races", "wins", "podiums", "fastest-laps", "laps"].map(|id| number(&f, id)), [Some(3.0), Some(1.0), Some(2.0), Some(1.0), Some(28.0)]);
        // nothing is claimed that the files do not say
        assert_eq!((number(&f, "poles"), number(&f, "distance")), (None, None));
        assert!(notes[1].starts_with("1 race without opponents was not counted"), "{notes:?}");
        let best = f.iter().find(|x| x.group == Group::Record).unwrap();
        assert_eq!((best.label.as_str(), best.value.clone()), ("Monza, Porsche", Some(Value::Number(107.9))));
        assert_eq!(tally(g, &sessions, &["Nobody".into()]), (vec![], vec![]));
    }

    #[test]
    fn people_come_before_the_computer() {
        let mut me = driver("Me", 1, 1, 1.0);
        me.human = true;
        let list = people(&[race(1, vec![driver("AI", 2, 1, 1.0), me.clone()]), race(2, vec![driver("AI", 1, 1, 1.0), me])]);
        assert_eq!(list, [Person { id: "Me".into(), name: "Me".into(), sessions: 2, me: false }]);
        assert_eq!(people(&[race(1, vec![driver("A", 1, 1, 1.0), driver("B", 2, 1, 1.0)])]).len(), 2);
    }
}
