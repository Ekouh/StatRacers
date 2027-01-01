//! Validation: which of several values of one statistic counts, and which values cannot be right.
//!
//! A game shows totals that only grow, records that only get better, and amounts that go up and down. Two pictures of the same
//! page are therefore never added: the highest, best or latest one counts and the others stay as its history. A value the person
//! decided against is marked and does not come back by itself. Nothing here changes a file when it is only opened.
use super::{games::{Growth, Stat}, racer::{Entry, GameProfile, Origin, Reading, Source}, value::{convert, Kind, Value}};
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum State {
    /// Nothing was there before.
    #[default]
    New,
    Same,
    /// A newer or better value of the same kind.
    Update,
    /// Older, not better, or only a part of what is known: kept in the history, and nothing to decide.
    Older,
    /// It contradicts what is there. The person decides.
    Differs,
}

/// How much of a driver's career a source sees: all of it, the time the platform measured, or only the files that are on this PC.
pub fn reach(s: &Source) -> u8 { match s.kind { Origin::Typed | Origin::Picture | Origin::Ai | Origin::File => 3, Origin::Service if s.name.contains("Garage") => 1, Origin::Game if !s.name.contains("Steam") => 1, _ => 2 } }

/// Two pictures are the same kind of source, whoever read them.
fn alike(a: &Source, b: &Source) -> bool { let picture = |s: &Source| matches!(s.kind, Origin::Picture | Origin::Ai); (picture(a) && picture(b)) || (a.kind == b.kind && (a.name == b.name || a.kind == Origin::File)) }

/// Whether `a` is from before `b`; not known when only one of them has a time of its own. What a service says is from the day it was asked.
fn before(a: &Reading, b: &Reading) -> Option<bool> {
    let timed = |r: &Reading| !r.taken.is_empty() || r.source.kind == Origin::Service;
    if timed(a) != timed(b) || a.when().is_empty() || b.when().is_empty() { return None; }
    // one of them may only name the day
    let n = a.when().len().min(b.when().len());
    Some(a.when().get(..n) < b.when().get(..n))
}

/// Whether `new` is the reading that the person has corrected to `now`, perhaps from another picture of the same screen.
fn corrected_before(now: &Reading, new: &Reading) -> bool {
    let digits = |t: &str| t.chars().filter(|c| c.is_alphanumeric()).collect::<String>();
    let new = if new.seen.is_empty() { new.value.as_ref().and_then(Value::number).map_or_else(String::new, super::value::grouped) } else { new.seen.clone() };
    !now.was.is_empty() && !new.is_empty() && digits(&now.was) == digits(&new)
}

/// Both numbers in the unit of the second.
fn numbers(a: &Reading, b: &Reading) -> Option<(f64, f64)> { let (x, y) = (a.value.as_ref()?.number()?, b.value.as_ref()?.number()?); Some((convert(x, &a.unit, &b.unit)?, y)) }

/// Whether an average was worked out from more than another one that sees the same part of the career; not known without both numbers.
fn larger(a: &Reading, b: &Reading) -> Option<bool> { let (x, y) = (a.sample?, b.sample?); (reach(&a.source) == reach(&b.source) && x != y).then_some(x > y) }

/// Whether `a` counts rather than `b`, by the rule for this kind of statistic.
pub fn beats(growth: Growth, a: &Reading, b: &Reading) -> bool {
    if a.same_value(b) { return false; }
    let (Some(_), Some(_)) = (&a.value, &b.value) else { return a.value.is_some() };
    if a.is_doubtful() != b.is_doubtful() { return b.is_doubtful(); }
    match (growth, numbers(a, b)) {
        (Growth::Up, Some((x, y))) => x > y,
        (Growth::Down, Some((x, y))) => x < y,
        // of two averages the one that knows more races counts
        (Growth::Latest, _) if larger(a, b).is_some() => larger(a, b) == Some(true),
        // a rating or an amount is as good as it is new, wherever it comes from
        (Growth::Latest, _) => (a.when(), reach(&a.source)) > (b.when(), reach(&b.source)),
        _ => (reach(&a.source), a.when()) > (reach(&b.source), b.when()),
    }
}

/// Compares a new value with what is there. The text says why, where that is not plain to see.
pub fn judge(growth: Growth, entry: Option<&Entry>, new: &Reading) -> (State, &'static str) {
    let Some(now) = entry.and_then(|e| e.now.as_ref()) else { return (State::New, "") };
    // an empty place is filled, not fought over; a name without a value changes nothing
    if now.value.is_none() { return (if new.value.is_none() { State::Same } else { State::New }, ""); }
    if new.value.is_none() { return (State::Differs, ""); }
    if now.same_value(new) { return (State::Same, ""); }
    if now.same_file(new) { return if now.was.is_empty() { (State::Update, "The same picture, read again.") } else { (State::Older, "You corrected this value of the same picture earlier.") }; }
    let old = entry.map(|e| &e.others[..]).unwrap_or_default();
    if old.iter().any(|o| o.declined && o.same_value(new)) { return (State::Older, "You kept the other value."); }
    if old.iter().any(|o| o.same_as(new)) { return (State::Older, "This is in the history already."); }
    if corrected_before(now, new) { return (State::Differs, "You corrected this reading earlier."); }
    if now.source.kind == Origin::Typed { return (State::Differs, "You typed the other value yourself."); }
    // a single race imported later never replaces what hundreds of races say
    if growth == Growth::Latest { match larger(new, now) { Some(true) => return (State::Update, ""), Some(false) => return (State::Older, "These files hold less than the value that is there was worked out from."), None => {} } }
    let (more, less) = (reach(&new.source) > reach(&now.source), reach(&new.source) < reach(&now.source));
    match (growth, numbers(new, now)) {
        (Growth::Up | Growth::Down, Some((x, y))) => {
            let better = if growth == Growth::Up { x > y } else { x < y };
            match () {
                _ if better && !less && (more || alike(&new.source, &now.source)) => (State::Update, ""),
                _ if better && less => (State::Differs, "The files show more than the value that is there, which may be old."),
                _ if better => (State::Differs, "Another source says something else."),
                _ if growth == Growth::Down => (State::Older, "The value that is there is better."),
                _ if less => (State::Older, "These files know only a part of what is there."),
                _ if before(new, now) == Some(true) => (State::Older, "This picture is older than the value that is there."),
                _ => (State::Differs, "A total does not become less. Perhaps a digit was read wrongly."),
            }
        }
        _ if before(new, now) == Some(true) => (State::Older, "This is older than the value that is there."),
        (Growth::Latest, _) if before(new, now) == Some(false) => (State::Update, ""),
        _ if less => (State::Older, "The value that is there comes from a source that knows more."),
        _ if more || alike(&new.source, &now.source) => (State::Update, ""),
        _ => (State::Differs, "Another source says something else."),
    }
}

impl Entry {
    /// A new value that counts from now on. The old one stays in the history unless it said the same. Values that would have
    /// counted by the rules instead are marked as decided against.
    pub fn accept(&mut self, growth: Growth, mut new: Reading) {
        new.declined = false;
        if let Some(old) = self.now.take() {
            // correcting what was typed a moment ago is no second opinion, and neither is reading the same picture again
            let corrected = (old.source.kind == Origin::Typed && new.source.kind == Origin::Typed && old.date == new.date) || (old.same_file(&new) && new.was.is_empty());
            if old.same_as(&new) { new.checked |= old.checked; } else if old.value.is_some() && !corrected { self.remember(old); }
        }
        self.others.retain(|o| !o.same_as(&new));
        for o in &mut self.others { o.declined = !o.same_value(&new) && (o.declined || beats(growth, o, &new)); }
        self.now = Some(new);
    }

    /// Keeps a value that does not count: another opinion, an older one, or one that says the same.
    pub fn remember(&mut self, r: Reading) {
        let declined = self.others.iter().any(|o| o.declined && o.same_value(&r));
        self.others.retain(|o| !o.same_as(&r));
        self.others.insert(0, Reading { declined: r.declined || declined, ..r });
    }

    /// The person keeps what is there although this value would count by the rules.
    pub fn decline(&mut self, growth: Growth, r: Reading) {
        let declined = self.now.as_ref().is_some_and(|n| beats(growth, &r, n));
        self.remember(Reading { declined, ..r });
    }

    /// Finds the value that counts among those that are left, after one was taken away. Says whether there is one. What the
    /// person decided against stays in the list, but never comes back by itself.
    pub fn settle(&mut self, growth: Growth) -> bool {
        if self.now.as_ref().is_some_and(|n| n.value.is_some()) { return true; }
        let free = |r: &&Reading| r.value.is_some() && !r.declined;
        let best = self.others.iter().filter(free).fold(None, |b: Option<&Reading>, r| match b { Some(b) if !beats(growth, r, b) => Some(b), _ => Some(r) }).cloned();
        if let Some(b) = best { self.others.retain(|o| *o != b); self.now = Some(Reading { declined: false, ..b }); }
        self.now.as_ref().is_some_and(|n| n.value.is_some())
    }

    /// The person decides for another value that is there: it counts from now on, and it was looked at.
    pub fn choose(&mut self, growth: Growth, i: usize) {
        if i >= self.others.len() { return; }
        let next = self.others.remove(i);
        self.accept(growth, Reading { checked: true, ..next });
    }

    /// Every value there is, the one that counts first.
    pub fn readings(&self) -> impl Iterator<Item = &Reading> { self.now.iter().chain(&self.others) }
}

/// One picture, file or service that values of a game come from.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Place { pub id: String, pub source: Source, pub file: String, pub taken: String, pub date: String, /** How many values came from it. */ pub values: usize, /** How many of them count now. */ pub counts: usize }

impl Reading {
    /// The same for everything that came from one place. A service is one place, whenever it was asked. Empty for typed values.
    pub fn place(&self) -> String {
        match self.source.kind {
            Origin::Typed => String::new(),
            Origin::Picture | Origin::Ai | Origin::File if !self.print.is_empty() => format!("print {}", self.print),
            Origin::Picture | Origin::Ai | Origin::File => format!("file {:?} {}", self.source.kind, if self.file.is_empty() { &self.date } else { &self.file }),
            _ => format!("from {:?} {}", self.source.kind, self.source.name),
        }
    }
}

impl GameProfile {
    /// Everything values were imported from, the newest first.
    pub fn places(&self) -> Vec<Place> {
        let mut all: Vec<Place> = Vec::new();
        for e in &self.entries {
            for (i, r) in e.readings().enumerate() {
                let id = r.place();
                if id.is_empty() || r.value.is_none() { continue; }
                let counts = usize::from(i == 0 && e.now.is_some() && !r.is_doubtful());
                match all.iter_mut().find(|p| p.id == id) {
                    Some(p) => { p.values += 1; p.counts += counts; if r.date > p.date { p.date.clone_from(&r.date); } }
                    None => all.push(Place { id, source: r.source.clone(), file: r.file.clone(), taken: r.taken.clone(), date: r.date.clone(), values: 1, counts }),
                }
            }
        }
        all.sort_by(|a, b| (&b.taken, &b.date).cmp(&(&a.taken, &a.date)));
        all
    }

    /// Gives the values of an entry of the person's own to a statistic of the list, where they are judged like any others.
    /// Answers with the name they had in their source.
    pub fn become_stat(&mut self, entry: &str, stat: &Stat) -> Result<String, String> {
        const GONE: &str = "This value is not there any more.";
        let at = self.entries.iter().position(|e| e.key == entry && !e.label.is_empty()).ok_or(GONE)?;
        let fits = |r: &Reading| match &r.value { None => true, Some(Value::Text(_)) => matches!(stat.kind, Kind::Text | Kind::Grade), Some(Value::Number(_)) => !matches!(stat.kind, Kind::Text | Kind::Grade) };
        if !self.entries[at].readings().all(fits) { return Err(format!("The value does not fit to {}.", stat.name)); }
        let mut old = self.entries.remove(at);
        // only its name was in doubt, and the person has just said what it means
        if let Some(n) = &mut old.now { n.checked = true; }
        let name = old.now.as_ref().map(|n| n.said.clone()).filter(|s| !s.is_empty()).unwrap_or(old.label);
        let i = self.entries.iter().position(|e| e.key == stat.id).unwrap_or_else(|| { self.entries.insert(at, Entry { key: stat.id.clone(), ..Entry::default() }); at });
        let (e, grows) = (&mut self.entries[i], stat.growth());
        for r in old.others.into_iter().rev().chain(old.now) {
            let better = r.value.is_some() && !r.declined && e.now.as_ref().is_none_or(|n| n.value.is_none() || (n.source.kind != Origin::Typed && beats(grows, &r, n)));
            // two lines of one picture or table are two values, not one read twice: the other stays in the history
            if better { let was = e.now.take(); e.accept(grows, r); if let Some(w) = was.filter(|w| w.value.is_some()) { e.remember(w); } } else if r.value.is_some() { e.remember(r); }
        }
        Ok(name)
    }

    /// Takes everything away that came from one place. Where it counted, the best of the values that are left counts again.
    /// Entries with nothing left go too. Says how many values it was.
    pub fn drop_place(&mut self, id: &str) -> usize {
        let mut gone = 0;
        let grows: Vec<Growth> = self.entries.iter().map(|e| self.stat(&e.key).map_or_else(|| super::games::growth(e.kind, None), Stat::growth)).collect();
        for (e, grows) in self.entries.iter_mut().zip(grows) {
            let before = e.readings().count();
            e.others.retain(|r| r.place() != id);
            if e.now.as_ref().is_some_and(|n| n.place() == id) { e.now = None; e.settle(grows); }
            gone += before - e.readings().count();
        }
        self.entries.retain(|e| e.hidden || e.now.is_some() || !e.others.is_empty());
        gone
    }
}

/// Something about the values of one game that cannot be right, and the statistics it is about.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Doubt { pub about: Vec<&'static str>, pub text: String }

/// Compares the statistics of one game with each other. `get` gives a value by the id of the common statistic, in its standard unit.
pub fn doubts(get: &dyn Fn(&str) -> Option<f64>) -> Vec<Doubt> {
    let mut out = Vec::new();
    let mut say = |about: &[&'static str], text: String| out.push(Doubt { about: about.to_vec(), text });
    let show = |v: f64| super::value::grouped(v);
    for (part, whole, text) in [("wins", "races", "More wins ({a}) than races ({b})."), ("podiums", "races", "More podiums ({a}) than races ({b})."), ("second-places", "races", "More second places ({a}) than races ({b})."), ("third-places", "races", "More third places ({a}) than races ({b})."), ("poles", "races", "More poles ({a}) than races ({b})."),
        ("wins", "podiums", "More wins ({a}) than podiums ({b})."), ("clean-races", "races", "More clean races ({a}) than races ({b})."), ("clean-laps", "laps", "More clean laps ({a}) than laps ({b})."), ("drift-distance", "distance", "More distance drifted ({a} km) than driven ({b} km)."), ("driving-time", "playtime", "More time driven than played.")] {
        if let (Some(a), Some(b)) = (get(part), get(whole)) { if a > b * 1.001 + 0.05 { say(&[part, whole], text.replace("{a}", &show(a)).replace("{b}", &show(b))); } }
    }
    if let (Some(a), Some(b), Some(c)) = (get("wins"), get("second-places"), get("third-places")) {
        let sum = a + b + c;
        if let Some(r) = get("races").filter(|r| sum > *r && a <= *r) { say(&["races", "wins", "second-places", "third-places"], format!("First, second and third places together ({}) are more than the races ({}).", show(sum), show(r))); }
        if let Some(p) = get("podiums").filter(|p| (sum - p).abs() > 0.5) { say(&["podiums"], format!("First, second and third places make {} podiums, not {}.", show(sum), show(p))); }
    }
    for (rate, part, whole) in [("win-rate", "wins", "races"), ("podium-rate", "podiums", "races")] {
        if let (Some(r), Some(a), Some(b)) = (get(rate), get(part), get(whole)) { let own = a / b.max(1.0) * 100.0; if b > 0.0 && a <= b && (own - r).abs() > 1.5 { say(&[rate], format!("The game shows {r} %, but {} of {} are {:.1} %.", show(a), show(b), own)); } }
    }
    if let Some(v) = get("top-speed").filter(|v| *v > 1000.0) { say(&["top-speed"], format!("{} km/h is faster than any car in a game.", show(v.round()))); }
    if let (Some(d), Some(t)) = (get("distance"), get("driving-time").or_else(|| get("playtime"))) { let speed = d / (t / 3600.0); if t > 3600.0 && speed > get("top-speed").unwrap_or(500.0).clamp(200.0, 500.0) { say(&["distance"], format!("{} km in this time would be {} km/h all the time.", show(d.round()), show(speed.round()))); } }
    out
}

/// A total that is suddenly several times as large: possible after a long time, but more often a digit too many.
pub fn leaps(growth: Growth, now: &Reading, new: &Reading) -> bool { growth == Growth::Up && numbers(new, now).is_some_and(|(x, y)| y > 0.0 && x > 3.0 * y && x - y >= 100.0) }

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::value::Value;

    fn picture(v: f64, taken: &str) -> Reading { Reading { value: Some(Value::Number(v)), source: Source { kind: Origin::Picture, ..Source::default() }, date: "2026-12-30".into(), taken: taken.into(), print: format!("{v}{taken}"), sure: 98, ..Reading::default() } }
    fn from(kind: Origin, name: &str, v: f64) -> Reading { Reading { value: Some(Value::Number(v)), source: Source { kind, name: name.into() }, date: "2026-12-30".into(), ..Reading::default() } }
    fn typed(v: f64) -> Reading { from(Origin::Typed, "", v) }
    fn entry(growth: Growth, all: &[Reading]) -> Entry { let mut e = Entry::default(); for r in all { e.accept(growth, r.clone()); } e }
    fn now(e: &Entry) -> f64 { e.now.as_ref().and_then(|n| n.value.as_ref()?.number()).unwrap_or(-1.0) }
    fn state(growth: Growth, there: Reading, new: Reading) -> State { judge(growth, Some(&entry(growth, &[there])), &new).0 }

    #[test]
    fn totals_that_were_read_again_grow_and_are_never_added() {
        let (day1, day2) = (picture(1057.0, "2026-12-01 10:00"), picture(1100.0, "2026-12-20 10:00"));
        assert_eq!(state(Growth::Up, day1.clone(), day2.clone()), State::Update);
        // the pictures in the wrong order: the older one only goes to the history
        assert_eq!(state(Growth::Up, day2.clone(), day1.clone()), State::Older);
        // fewer wins on a later day cannot be
        assert_eq!(state(Growth::Up, day2.clone(), picture(110.0, "2026-12-25 10:00")), State::Differs);
        let mut e = entry(Growth::Up, &[day1.clone(), day2]);
        assert_eq!((now(&e), e.others.len()), (1100.0, 1));
        // taking the newer picture away brings the older value back
        e.now = None;
        assert!(e.settle(Growth::Up) && now(&e) == 1057.0);
        e.now = None;
        assert!(!e.settle(Growth::Up) && e.now.is_none());
    }

    #[test]
    fn amounts_follow_the_latest_picture_and_records_the_best() {
        let (old, new) = (picture(50_000.0, "2026-12-01 10:00"), picture(1200.0, "2026-12-20 10:00"));
        assert_eq!((state(Growth::Latest, old.clone(), new.clone()), state(Growth::Latest, new, old)), (State::Update, State::Older));
        let (slow, fast) = (picture(108.0, "2026-12-20 10:00"), picture(107.329, "2026-12-01 10:00"));
        assert_eq!((state(Growth::Down, slow.clone(), fast.clone()), state(Growth::Down, fast, slow)), (State::Update, State::Older));
    }

    #[test]
    fn units_do_not_decide() {
        let kmh = Reading { unit: "km/h".into(), ..picture(390.0, "2026-11-20 10:00") };
        let mph = Reading { unit: "mph".into(), ..picture(250.0, "2026-12-01 10:00") };
        // 250 mph are 402 km/h
        assert_eq!(state(Growth::Up, mph.clone(), kmh.clone()), State::Older);
        assert!(beats(Growth::Up, &mph, &kmh) && !beats(Growth::Up, &kmh, &mph));
        assert_eq!(state(Growth::Up, Reading { unit: "mi".into(), ..picture(100.0, "") }, Reading { unit: "km".into(), ..picture(160.934, "x") }), State::Same);
    }

    #[test]
    fn a_decision_of_the_person_stays() {
        // a digit too many was read, and the person typed the right number
        let mut e = entry(Growth::Up, &[picture(11057.0, "2026-12-01 10:00"), typed(1057.0)]);
        assert!(now(&e) == 1057.0 && e.others[0].declined);
        // the same wrong picture under another name is not asked about again, and never comes back by itself
        assert_eq!(judge(Growth::Up, Some(&e), &Reading { print: "copy".into(), ..picture(11057.0, "2026-12-01 10:00") }).0, State::Older);
        e.accept(Growth::Up, picture(1060.0, "2026-12-05 10:00"));
        e.now = None;
        assert!(e.settle(Growth::Up) && now(&e) == 1057.0);
        // what was typed is never replaced without a question
        assert_eq!(state(Growth::Up, typed(900.0), picture(1057.0, "")), State::Differs);
        let mut e = entry(Growth::Up, &[typed(900.0)]);
        e.decline(Growth::Up, picture(1057.0, ""));
        assert!(now(&e) == 900.0 && e.others[0].declined);
        e.decline(Growth::Up, picture(880.0, ""));
        assert!(!e.others[0].declined);
    }

    #[test]
    fn what_was_decided_against_never_comes_back_by_itself() {
        let wrong = |taken: &str| picture(11057.0, taken);
        let right = picture(1060.0, "2026-12-05 10:00");
        let mut e = entry(Growth::Up, &[wrong("2026-12-01 10:00"), right.clone()]);
        // the same wrong number in a third picture is no new opinion
        e.decline(Growth::Up, wrong("2026-12-07 10:00"));
        e.remember(wrong("2026-12-08 10:00"));
        assert!(now(&e) == 1060.0 && e.others.len() == 3 && e.others.iter().all(|o| o.declined));
        e.now = None;
        assert!(!e.settle(Growth::Up) && e.now.is_none() && e.others.len() == 3, "nothing counts until the person chooses");
        e.choose(Growth::Up, 0);
        assert!(now(&e) == 11057.0 && e.others.iter().all(|o| !o.declined), "choosing it takes the decision back");
        // corrected, and then another picture of the same screen is misread in the same way
        let e = entry(Growth::Up, &[Reading { was: "1,087".into(), checked: true, ..picture(1057.0, "2026-12-01 10:00") }]);
        let again = Reading { seen: "1087".into(), ..picture(1087.0, "2026-12-01 10:05") };
        assert_eq!(judge(Growth::Up, Some(&e), &again), (State::Differs, "You corrected this reading earlier."));
        assert_eq!(judge(Growth::Up, Some(&e), &picture(1090.0, "2026-12-09 10:05")).0, State::Update);
    }

    #[test]
    fn a_rating_follows_the_newest_source() {
        let (march, garage) = (picture(2150.0, "2026-03-01 10:00"), from(Origin::Service, "Garage 61", 3127.0));
        assert_eq!((state(Growth::Latest, march.clone(), garage.clone()), state(Growth::Latest, garage.clone(), march.clone())), (State::Update, State::Older));
        assert!(beats(Growth::Latest, &garage, &march) && !beats(Growth::Latest, &march, &garage));
        // a picture of the same day is no older than the answer of that day
        assert_eq!(state(Growth::Latest, garage, picture(3100.0, "2026-12-30 09:00")), State::Update);
        // totals: these laps are still only a part of the career
        assert_eq!(state(Growth::Up, march, from(Origin::Service, "Garage 61", 40.0)), State::Older);
    }

    #[test]
    fn an_average_of_many_races_is_not_replaced_by_one_of_a_few() {
        let of = |v: f64, races: f64| Reading { sample: Some(races), ..from(Origin::Game, "Race results", v) };
        assert_eq!((state(Growth::Latest, of(60.0, 200.0), of(100.0, 1.0)), state(Growth::Latest, of(100.0, 1.0), of(60.0, 200.0))), (State::Older, State::Update));
        // whichever came first, the larger one counts, also after a source is taken away
        for all in [[of(60.0, 200.0), of(100.0, 1.0)], [of(100.0, 1.0), of(60.0, 200.0)]] { assert!(beats(Growth::Latest, &all[0], &all[1]) == (all[0].sample == Some(200.0))); }
        // what someone typed is never replaced without a question
        assert_eq!(state(Growth::Latest, typed(7.0), of(6.0, 500.0)), State::Differs);
        // without the numbers the newer one counts as before, and values of earlier versions are saved without anything new
        assert_eq!(state(Growth::Latest, from(Origin::Game, "Race results", 7.0), of(6.0, 5.0)), State::Update);
        assert!(!serde_json::to_string(&typed(7.0)).unwrap().contains("sample"));
    }

    #[test]
    fn files_that_know_only_a_part_do_not_replace_a_career() {
        let (career, files, steam) = (picture(1495.0, "2026-12-01 10:00"), from(Origin::Game, "", 40.0), from(Origin::Service, "Steam", 45.0));
        assert_eq!((state(Growth::Up, career.clone(), files.clone()), state(Growth::Up, files.clone(), career.clone())), (State::Older, State::Update));
        // more in a part than in the whole: the picture is out of date, or something is wrong
        assert_eq!(state(Growth::Up, picture(30.0, ""), files), State::Differs);
        assert_eq!(state(Growth::Up, career, steam), State::Older);
    }

    #[test]
    fn the_same_picture_never_counts_as_news() {
        let p = picture(1057.0, "2026-12-01 10:00");
        let e = entry(Growth::Up, std::slice::from_ref(&p));
        assert_eq!(judge(Growth::Up, Some(&e), &p).0, State::Same);
        // read better by a newer version of the program
        let better = Reading { value: Some(Value::Number(1067.0)), ..p.clone() };
        assert_eq!(judge(Growth::Up, Some(&e), &better).0, State::Update);
        let mut e2 = e.clone();
        e2.accept(Growth::Up, better.clone());
        assert_eq!((now(&e2), e2.others.len()), (1067.0, 0));
        // corrected by the person: reading it again does not undo that
        let mut e = e;
        e.accept(Growth::Up, Reading { value: Some(Value::Number(1075.0)), was: "1057".into(), checked: true, ..p.clone() });
        assert_eq!(judge(Growth::Up, Some(&e), &p).0, State::Older);
        // another picture that says the same is a second witness: with the first one gone, the value stays
        let mut e = entry(Growth::Up, &[p]);
        e.remember(picture(1057.0, "2026-12-02 10:00"));
        e.now = None;
        assert!(e.settle(Growth::Up) && now(&e) == 1057.0);
    }

    #[test]
    fn what_cannot_be_is_noticed() {
        let look = |v: &[(&str, f64)]| doubts(&|id| v.iter().find(|x| x.0 == id).map(|x| x.1)).into_iter().map(|d| d.about[0]).collect::<Vec<_>>();
        // the owner's own numbers fit together
        assert!(look(&[("races", 1495.0), ("wins", 1057.0), ("second-places", 229.0), ("third-places", 76.0), ("distance", 23106.5), ("drift-distance", 391.4), ("playtime", 2_388_054.0), ("top-speed", 473.8)]).is_empty());
        assert_eq!(look(&[("races", 149.0), ("wins", 1057.0)]), ["wins"]);
        assert_eq!(look(&[("races", 1300.0), ("wins", 1057.0), ("second-places", 229.0), ("third-places", 76.0)]), ["races"]);
        assert_eq!(look(&[("podiums", 1400.0), ("wins", 1057.0), ("second-places", 229.0), ("third-places", 76.0)]), ["podiums"]);
        assert_eq!(look(&[("races", 100.0), ("wins", 50.0), ("win-rate", 12.0)]), ["win-rate"]);
        assert_eq!(look(&[("distance", 143_577.0), ("playtime", 36_000.0), ("top-speed", 4738.0)]), ["top-speed", "distance"]);
        assert!(leaps(Growth::Up, &typed(14357.0), &typed(143_577.0)) && !leaps(Growth::Up, &typed(10.0), &typed(60.0)) && !leaps(Growth::Latest, &typed(1.0), &typed(1e6)));
    }
}
