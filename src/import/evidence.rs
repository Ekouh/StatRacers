//! What race results say about a driver compared with those they raced against, for the nine driver statistics.
//!
//! Everything here is relative: only drivers of the same class in the same session are compared, never lap times of different
//! tracks, cars or games. Each race gives one share between 0 and 1, and the races are averaged, so a long race or a full one
//! does not count more than another. Races with few rivals count less. Each value keeps the number of races behind it.
use super::{known, laps::median, races::{Driver, Session, What}, Finding};
use crate::model::{games::Game, value::{grouped, Value}};
use std::collections::BTreeMap;

/// A race against this many rivals or more counts in full, one against fewer in proportion.
const FULL: f64 = 10.0;
/// Two races under the same conditions are needed before they say anything, and this many ordinary races pull each of them
/// towards the driver's own average, because a few races are mostly luck.
const TWICE: usize = 2;
const PULL: f64 = 8.0;
/// Chances of the whole field are needed to know how hard passing is on these tracks.
const FIELD_CHANCES: f64 = 30.0;

/// The average of shares with weights, and what the races are worth together.
#[derive(Default)]
struct Mean { sum: f64, weight: f64, races: usize, rivals: usize }
impl Mean {
    fn add(&mut self, share: f64, rivals: usize) { let w = (rivals as f64 / FULL).min(1.0); self.sum += share * w; self.weight += w; self.races += 1; self.rivals += rivals; }
    fn value(&self) -> Option<f64> { (self.weight > 0.0).then_some(self.sum / self.weight) }
}

/// The part of the rivals `mine` is better than. The same counts half. Nothing without a rival who has a value.
fn beaten(mine: f64, others: impl Iterator<Item = f64>) -> Option<(f64, usize)> {
    let (mut won, mut n) = (0.0, 0);
    for o in others { n += 1; won += if (o - mine).abs() < 1e-9 { 0.5 } else if o > mine { 1.0 } else { 0.0 }; }
    (n > 0).then_some((won / n as f64, n))
}

/// The others of the same class who drove. Those who shared a car with the driver are no rivals.
fn rivals<'a>(s: &'a Session, me: &'a Driver) -> impl Iterator<Item = &'a Driver> { s.drivers.iter().filter(move |d| d.id != me.id && d.class == me.class && (d.laps > 0 || d.best.is_some()) && !(d.place.is_some() && d.place == me.place)) }

/// The share of the class behind a place, and how many rivals there were. Who has no place did not finish and is behind.
fn behind(s: &Session, me: &Driver, place: fn(&Driver) -> Option<u32>) -> Option<(f64, usize)> {
    let mine = place(me)?;
    let mut others: Vec<Option<u32>> = rivals(s, me).map(place).collect();
    if others.is_empty() {
        // only the size of the field is known. In a race of several classes that says nothing about the own one
        let n = s.field.filter(|n| *n > 1 && *n >= mine && !me.in_class && s.drivers.len() < *n as usize)? as usize - 1;
        return Some((1.0 - f64::from(mine - 1) / n as f64, n));
    }
    // drivers who share a car have one place
    others.sort_unstable();
    others.dedup_by(|a, b| a.is_some() && a == b);
    Some((others.iter().filter(|p| p.is_none_or(|p| p > mine)).count() as f64 / others.len() as f64, others.len()))
}

/// How unclean a race was: everything the file lists, for each lap driven.
fn dirt(d: &Driver) -> Option<f64> {
    let all = [d.incidents, d.contacts, d.penalties, d.warnings];
    if all.iter().all(Option::is_none) || d.laps == 0 { return None; }
    Some(all.iter().flatten().sum::<f64>() / f64::from(d.laps))
}

fn pace(d: &Driver) -> Option<f64> { d.run.and_then(|r| r.pace).or(d.average.filter(|_| d.laps >= 3)) }
/// How uneven the laps were. Where a file only has the average lap, how far it is from the best one says something similar.
fn uneven(d: &Driver) -> Option<f64> { d.run.map_or_else(|| Some(d.average.filter(|_| d.laps >= 6)? / d.best? - 1.0), |r| r.spread) }

/// The weaker half of the conditions a driver raced in, against their own average. Each condition is a track, a class or car, a
/// kind of racing or the weather, with at least two races.
fn weaker(races: &[(&Session, &Driver, f64, usize)]) -> Option<(f64, usize)> {
    let overall = races.iter().map(|r| r.2).sum::<f64>() / races.len().max(1) as f64;
    let kinds: [fn(&Session, &Driver) -> String; 4] = [|s, _| s.track.clone(), |_, d| if d.class.is_empty() { d.car.clone() } else { d.class.clone() }, |s, _| s.discipline.clone(), |s, _| s.wet.map(|w| if w { "wet" } else { "dry" }.to_string()).unwrap_or_default()];
    let mut all: Vec<f64> = Vec::new();
    for of in kinds {
        let mut groups: BTreeMap<String, Vec<f64>> = BTreeMap::new();
        for (s, d, share, _) in races { let k = of(s, d); if !k.is_empty() { groups.entry(k).or_default().push(*share); } }
        let means: Vec<f64> = groups.values().filter(|g| g.len() >= TWICE).map(|g| (g.iter().sum::<f64>() + PULL * overall) / (g.len() as f64 + PULL)).collect();
        // one track alone is no variety
        if means.len() > 1 { all.extend(means); }
    }
    all.sort_by(f64::total_cmp);
    let half = &all[..all.len().div_ceil(2)];
    (!half.is_empty()).then(|| (half.iter().sum::<f64>() / half.len() as f64, all.len()))
}

/// `mine` are the sessions of one driver, each once, with their own line in it.
pub fn evidence(game: &Game, mine: &[(&Session, &Driver)]) -> Vec<Finding> {
    let mut out: Vec<Finding> = Vec::new();
    let mut add = |id: &str, v: f64, digits: i32, sample: f64, note: String| { let k = 10f64.powi(digits); out.extend(known(game, id, Value::Number((v * k).round() / k), &note).map(|f| Finding { sample: Some((sample * 10.0).round() / 10.0), ..f })); };
    let races: Vec<(&Session, &Driver)> = mine.iter().filter(|(s, d)| s.what == What::Race && (d.laps > 0 || d.place.is_some_and(|_| d.finished)) && s.field.unwrap_or(s.drivers.len() as u32) > 1).copied().collect();
    let quali: Vec<(&Session, &Driver)> = mine.iter().filter(|(s, _)| s.what == What::Qualifying).copied().collect();
    let say = |m: &Mean| format!("From {} against {}", super::races::plural(m.races, "race"), super::races::plural(m.rivals, "rival"));

    // places
    for (id, place) in [("average-finish", (|d: &Driver| d.place) as fn(&Driver) -> Option<u32>), ("average-start", |d| d.grid)] {
        let v: Vec<f64> = races.iter().filter_map(|(_, d)| place(d)).map(f64::from).collect();
        if !v.is_empty() { add(id, v.iter().sum::<f64>() / v.len() as f64, 2, v.len() as f64, format!("From {}", super::races::plural(v.len(), "race"))); }
    }
    let share = |place: fn(&Driver) -> Option<u32>| { let (mut m, mut all) = (Mean::default(), Vec::new()); for (s, d) in &races { if let Some((x, n)) = behind(s, d, place) { m.add(x, n); all.push((*s, *d, x, n)); } } (m, all) };
    let (finish, finished) = share(|d| d.place);
    if finish.races > 0 { add("average-field", finish.rivals as f64 / finish.races as f64 + 1.0, 1, finish.races as f64, format!("From {}", super::races::plural(finish.races, "race"))); }
    if let Some(v) = finish.value() { add("finish-beaten", v * 100.0, 1, finish.weight, say(&finish)); }
    let (start, _) = share(|d| d.grid);
    if let Some(v) = start.value() { add("start-beaten", v * 100.0, 1, start.weight, say(&start)); }

    // values of the race itself, compared within the class
    let compare = |list: &[(&Session, &Driver)], of: fn(&Driver) -> Option<f64>| { let mut m = Mean::default(); for (s, d) in list { if let Some((x, n)) = of(d).and_then(|v| beaten(v, rivals(s, d).filter_map(of))) { m.add(x, n); } } m };
    // how much slower than the best of the class; not in a race against one or two, where the best says little
    let gap = |list: &[(&Session, &Driver)], of: fn(&Driver) -> Option<f64>| -> Vec<f64> { list.iter().filter_map(|(s, d)| { let (v, o): (f64, Vec<f64>) = (of(d)?, rivals(s, d).filter_map(of).collect()); (o.len() > 2).then(|| { let best = o.into_iter().fold(v, f64::min); (v / best - 1.0) * 100.0 }) }).collect() };
    for (id, far, list, of) in [("pace-beaten", "pace-gap", &races, pace as fn(&Driver) -> Option<f64>), ("quali-beaten", "quali-gap", &quali, |d| d.best)] {
        let m = compare(list, of);
        if let Some(v) = m.value() { add(id, v * 100.0, 1, m.weight, if id == "quali-beaten" { format!("From {} against {}", super::races::plural(m.races, "qualifying session"), super::races::plural(m.rivals, "rival")) } else { say(&m) }); }
        let g = gap(list, of);
        let n = g.len();
        if let Some(v) = median(g) { add(far, v, 2, n as f64, format!("The middle one of {}", super::races::plural(n, if id == "quali-beaten" { "qualifying session" } else { "race" }))); }
    }
    let runs: Vec<f64> = races.iter().filter_map(|(_, d)| d.run?.spread).collect();
    let laps: u32 = races.iter().filter_map(|(_, d)| d.run.filter(|r| r.spread.is_some())).map(|r| r.clean).sum();
    let n = runs.len();
    if let Some(v) = median(runs) { add("lap-spread", v, 2, f64::from(laps), format!("From {} clean laps in {}", grouped(f64::from(laps)), super::races::plural(n, "race"))); }
    for (id, of) in [("steady-beaten", uneven as fn(&Driver) -> Option<f64>), ("clean-beaten", dirt), ("late-beaten", |d| d.run?.fade)] {
        let m = compare(&races, of);
        if let Some(v) = m.value() { add(id, v * 100.0, 1, m.weight, if id == "late-beaten" { say(&m).replace(" race", " long race") } else { say(&m) }); }
    }

    passes(&races, &mut add);

    // adaptability: only races against several rivals, and enough of them
    let full: Vec<_> = finished.into_iter().filter(|r| r.3 > 2).collect();
    if full.len() >= 3 * TWICE { if let Some((v, n)) = weaker(&full) { add("weaker-beaten", v * 100.0, 1, n as f64, format!("From {n} different conditions (tracks, classes, kinds of racing, weather) in {}", super::races::plural(full.len(), "race"))); } }

    // how strong the others were, where the game rates them
    let fields: Vec<f64> = races.iter().filter_map(|(s, d)| { let o: Vec<f64> = rivals(s, d).filter_map(|r| r.rating).collect(); if o.is_empty() { s.strength } else { Some(o.iter().sum::<f64>() / o.len() as f64) } }).collect();
    if !fields.is_empty() { add("field-strength", fields.iter().sum::<f64>() / fields.len() as f64, 0, fields.len() as f64, format!("From {}", super::races::plural(fields.len(), "race"))); }
    out
}

/// Overtaking and defending: what the driver made of being close behind and close ahead, beside what the others made of it in the
/// same races. No file says how often someone tried, so these are chances and not attempts.
fn passes(races: &[(&Session, &Driver)], add: &mut dyn FnMut(&str, f64, i32, f64, String)) {
    let rows: Vec<[f64; 6]> = races.iter().filter_map(|(s, d)| {
        let r = d.run?;
        // the others among themselves
        let (c, p) = s.drivers.iter().filter(|o| o.class == d.class).filter_map(|o| o.run).fold((0, 0), |a, o| (a.0 + o.chances, a.1 + o.passed));
        let (own_c, own_p) = (r.chances + r.pressed, r.passed + (r.pressed - r.held));
        Some([r.chances, r.passed, r.pressed, r.held, c.saturating_sub(own_c), p.saturating_sub(own_p)].map(f64::from))
    }).collect();
    let sum = |i: usize| rows.iter().map(|r| r[i]).sum::<f64>();
    let (chances, passed, pressed, held, all, used) = (sum(0), sum(1), sum(2), sum(3), sum(4), sum(5));
    if all < FIELD_CHANCES { return; }
    let usual = used / all;
    // passing is easier on some tracks: each race is compared with what the others made of it, pulled to the average of all races
    let field = |own: usize, n: f64| rows.iter().map(|r| r[own] * (r[5] + 10.0 * usual) / (r[4] + 10.0)).sum::<f64>() / n;
    let others = format!("Compared with {} chances of the others in the same races", grouped(all));
    if chances > 0.0 {
        add("pass-rate", passed / chances * 100.0, 1, chances, format!("{} of {} laps begun less than a second behind a car of your class", grouped(passed), grouped(chances)));
        add("pass-rate-field", field(0, chances) * 100.0, 1, chances, others.clone());
    }
    if pressed > 0.0 {
        add("hold-rate", held / pressed * 100.0, 1, pressed, format!("{} of {} laps begun with a car of your class less than a second behind", grouped(held), grouped(pressed)));
        add("hold-rate-field", (1.0 - field(2, pressed)) * 100.0, 1, pressed, others);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{import::{readers::{reader, scan}, review, take, Haul, State}, model::{games::registry, racer::{GameProfile, Origin, Racer, Source}, ratings::{ratings, shares}}};
    use std::path::PathBuf;

    fn n(f: &[Finding], id: &str) -> Option<(f64, f64)> { f.iter().find(|x| x.stat.as_deref() == Some(id)).map(|x| (x.value.as_ref().and_then(Value::number).unwrap(), x.sample.unwrap_or(-1.0))) }
    fn note<'a>(f: &'a [Finding], id: &str) -> &'a str { f.iter().find(|x| x.stat.as_deref() == Some(id)).map_or("", |x| &x.note) }
    /// Everything a folder with these files says about one driver, the way the program reads it.
    fn read(id: &str, game: &str, files: &[String], who: &str) -> Vec<Finding> {
        static NUMBER: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);
        let d = std::env::temp_dir().join(format!("statracers-evidence-{}-{}", std::process::id(), NUMBER.fetch_add(1, std::sync::atomic::Ordering::Relaxed)));
        std::fs::create_dir_all(&d).unwrap();
        for (i, t) in files.iter().enumerate() { std::fs::write(d.join(format!("{i:03}.{}", if t.starts_with('<') { "xml" } else { "json" })), t).unwrap(); }
        let g = registry().game(game).unwrap();
        let s = scan(reader(id).unwrap(), g, &[PathBuf::from(&d)]);
        assert_eq!((s.read, s.refused.clone()), (files.len(), vec![]));
        let f = s.findings(g, &[who.into()]).0;
        std::fs::remove_dir_all(&d).unwrap();
        f
    }
    /// Takes the findings over as a person would who only presses the button.
    fn import(r: &mut Racer, game: &str, f: Vec<Finding>) -> Vec<(String, State)> {
        if r.game(game).is_none() { r.games.push(GameProfile { key: game.into(), game: game.into(), platform: "PC".into(), ..GameProfile::default() }); }
        let h = Haul { source: Source { kind: Origin::Game, name: "Race results".into() }, findings: f, checked: true, ..Haul::default() };
        let rows = review(r, game, &h).0;
        take(r, game, &h.source, &rows, "2026-12-30").unwrap();
        rows.iter().map(|r| (r.key.clone(), r.state)).collect()
    }

    /// One car in a race of rFactor 2 or Le Mans Ultimate.
    struct Car<'a> { name: &'a str, class: &'a str, grid: usize, place: usize, times: Vec<f64>, pit: usize, status: &'a str }
    fn xml(what: &str, when: i64, track: &str, cars: &[Car], stream: &str) -> String {
        let own = |c: &Car, f: fn(&Car) -> usize| cars.iter().filter(|o| o.class == c.class && f(o) <= f(c)).count();
        let list: String = cars.iter().map(|c| {
            let mut et = 0.0;
            let laps: String = c.times.iter().enumerate().map(|(i, t)| { let l = format!("<Lap num=\"{}\" p=\"{}\" et=\"{et:.3}\" fuel=\"0.9\"{}>{}</Lap>", i + 1, c.place, if i + 1 == c.pit { " pit=\"1\"" } else { "" }, if *t > 0.0 { format!("{t:.4}") } else { "--.----".into() }); et += t.abs(); l }).collect();
            let best = c.times.iter().filter(|t| **t > 0.0).fold(f64::MAX, |a, b| a.min(*b));
            format!("<Driver><Name>{}</Name><CarType>{} car</CarType><CarClass>{}</CarClass><isPlayer>{}</isPlayer><GridPos>{}</GridPos><Position>{}</Position><ClassGridPos>{}</ClassGridPos><ClassPosition>{}</ClassPosition>{laps}<BestLapTime>{best:.4}</BestLapTime><Laps>{}</Laps><FinishStatus>{}</FinishStatus></Driver>", c.name, c.class, c.class, u8::from(c.name.starts_with("Ines")), c.grid, c.place, own(c, |c| c.grid), own(c, |c| c.place), c.times.len(), c.status)
        }).collect();
        format!("<?xml version=\"1.0\" encoding=\"utf-8\"?><rFactorXML version=\"1.0\"><RaceResults><DateTime>{when}</DateTime><TrackVenue>{track}</TrackVenue><TrackCourse>{track}</TrackCourse><TrackLength>4500.0</TrackLength><{what}><DateTime>{when}</DateTime><Stream>{stream}</Stream>{list}</{what}></RaceResults></rFactorXML>")
    }
    fn car<'a>(name: &'a str, class: &'a str, grid: usize, place: usize, times: Vec<f64>) -> Car<'a> { Car { name, class, grid, place, times, pit: 0, status: "Finished Normally" } }

    #[test]
    fn one_race_of_several_classes_as_calculated_by_hand() {
        let even = |first: f64, t: f64| { let mut v = vec![first]; v.extend([t; 9]); v };
        let mut mine = even(106.0, 100.0);
        (mine[3], mine[4], mine[5]) = (118.0, 131.0, 100.4);
        let mut out = even(107.5, 101.0);
        out.truncate(4);
        let cars = [car("Hugo Brandt", "Hyper", 1, 1, even(92.0, 90.0)), Car { pit: 4, ..car("Ines Falk", "GT3", 4, 3, mine) }, car("Tom Arden", "GT3", 2, 2, even(104.0, 99.0)), car("Ravi & Moss", "GT3", 3, 4, even(105.0, 102.0)), Car { status: "DNF", ..car("Kaja Lind", "GT3", 5, 5, out) }];
        let stream = "<ChatMessage et=\"1.0\">hi <there & you</ChatMessage><Incident et=\"5.7\">Ines Falk(3) reported contact (0.10) with another vehicle Ravi & Moss(7)</Incident><Incident et=\"5.9\">Ravi & Moss(7) reported contact (0.10) with another vehicle Ines Falk(3)</Incident><Incident et=\"6.4\">Ravi & Moss(7) reported contact (0.31) with another vehicle Ines Falk(3)</Incident><Incident et=\"44.1\">Ravi & Moss(7) reported contact (1.00) with Wing</Incident><Penalty et=\"50.0\">Ravi & Moss received Stop/Go penalty, 10s, 0laps. Reason</Penalty><Penalty et=\"90.0\">Ravi & Moss served Stop/Go penalty, 0 remaining</Penalty><Score et=\"92.0\">Hugo Brandt(1) lap=1 point=0 t=92.000 et=92.000</Score>";
        let f = read("rfactor-xml", "le-mans-ultimate", &[xml("Race", 1_700_000_000, "Fuji", &cars, stream)], "Ines Falk");
        // three rivals in the class count 0.3 of a race. The Hypercar is no rival
        assert_eq!((n(&f, "start-beaten"), n(&f, "finish-beaten"), n(&f, "average-field")), (Some((33.3, 0.3)), Some((66.7, 0.3)), Some((4.0, 1.0))));
        // the stop and the lap after it are left out: 100.0 against 99, 102 and 101
        assert_eq!((n(&f, "pace-beaten"), n(&f, "pace-gap")), (Some((66.7, 0.3)), Some((1.01, 1.0))));
        // seven clean laps: from one to the next four times 0 and once 0.4 s, so the middle one is 0. 118 to 100.4 is no step
        assert_eq!(n(&f, "lap-spread"), Some((0.0, 7.0)));
        // one contact in ten laps: Ravi & Moss had two and a penalty, the other two none
        assert_eq!((n(&f, "clean-beaten"), n(&f, "contacts"), n(&f, "penalties")), (Some((33.3, 0.3)), Some((1.0, -1.0)), Some((0.0, -1.0))));
        assert_eq!((n(&f, "weaker-beaten"), n(&f, "late-beaten"), n(&f, "pass-rate"), n(&f, "clean-laps")), (None, None, None, None));
        assert_eq!(note(&f, "finish-beaten"), "From 1 race against 3 rivals");
        // a log in a form that is not known says nothing about penalties, and that is not zero
        let strange = xml("Race", 1_700_000_000, "Fuji", &cars, "<Penalty Driver=\"Ines Falk\" et=\"3\">something new</Penalty>");
        assert_eq!(n(&read("rfactor-xml", "le-mans-ultimate", &[strange], "Ines Falk"), "penalties"), None);
        // alone, or alone in the class, there is nobody to compare with
        for only in [&cars[1..2], &cars[..2]] { let f = read("rfactor-xml", "le-mans-ultimate", &[xml("Race", 1_700_000_000, "Fuji", only, "")], "Ines Falk"); assert!(["finish-beaten", "start-beaten", "pace-beaten", "pace-gap", "clean-beaten", "average-field"].iter().all(|id| n(&f, id).is_none()), "{f:?}"); }
    }

    /// Numbers that look like chance and are the same every time.
    struct Dice(u64);
    impl Dice {
        fn even(&mut self) -> f64 { self.0 = self.0.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1_442_695_040_888_963_407); (self.0 >> 33) as f64 / f64::from(1u32 << 31) }
        fn bell(&mut self) -> f64 { (0..12).map(|_| self.even()).sum::<f64>() - 6.0 }
    }
    const NAMES: [&str; 12] = ["Ana Voss", "Ben Carrow", "Cleo Marsh", "Dario Penn", "Emil Stroud", "Ines Falk", "Gus Halden", "Hana Orly", "Ivo Lenz", "Jo Tarrant", "Kaja Lind", "Lou Merrit"];

    /// Races of 25 laps with twelve drivers, each 0.25% slower than the one before, and as uneven as `uneven` says. Every race has a
    /// qualifying session. `me` is the place of Ines Falk among them.
    fn season(races: usize, me: usize, uneven: f64) -> Vec<String> {
        let mut dice = Dice(20_261_230);
        let mut names = NAMES.to_vec();
        let i = names.iter().position(|n| n.starts_with("Ines")).unwrap();
        let own = names.remove(i);
        names.insert(me, own);
        let mut files = Vec::new();
        for r in 0..races {
            let (track, base) = [("Fuji", 100.0), ("Spa", 135.0), ("Imola", 101.0)][r % 3];
            let when = 1_700_000_000 + 90_000 * r as i64;
            let usual = |k: usize| base * (1.0 + 0.0025 * k as f64);
            let noise = |k: usize| if names[k].starts_with("Ines") { uneven } else { 0.006 };
            let quali: Vec<Vec<f64>> = (0..12).map(|k| (0..4).map(|_| usual(k) * (0.985 + 0.004 * dice.bell().abs())).collect()).collect();
            let order = |of: &[f64]| { let mut v: Vec<usize> = (0..12).collect(); v.sort_by(|a, b| of[*a].total_cmp(&of[*b])); let mut p = vec![0; 12]; for (i, k) in v.iter().enumerate() { p[*k] = i + 1; } p };
            let grid = order(&quali.iter().map(|q| q.iter().fold(f64::MAX, |a, b| a.min(*b))).collect::<Vec<_>>());
            files.push(xml("Qualify", when, track, &(0..12).map(|k| car(names[k], "GT3", grid[k], grid[k], quali[k].clone())).collect::<Vec<_>>(), ""));
            // late in the race the uneven ones lose more
            let laps: Vec<Vec<f64>> = (0..12).map(|k| (0..25).map(|l| usual(k) * (1.0 + noise(k) * dice.bell() + f64::from(l) * noise(k) * 0.01) + if l == 0 { 4.0 + 0.4 * grid[k] as f64 } else { 0.0 }).collect()).collect();
            let place = order(&laps.iter().map(|l| l.iter().sum()).collect::<Vec<_>>());
            let mut stream = String::new();
            for (k, name) in names.iter().enumerate() { for h in 0..(noise(k) * 500.0 * dice.even()) as usize { stream += &format!("<Incident et=\"{}\">{name}(3) reported contact (0.50) with another vehicle Someone(1)</Incident>", 100 * h + 50); } }
            files.push(xml("Race", when + 3600, track, &(0..12).map(|k| car(names[k], "GT3", grid[k], place[k], laps[k].clone())).collect::<Vec<_>>(), &stream));
        }
        files
    }

    #[test]
    fn a_season_of_files_gives_all_nine_and_better_drivers_get_more() {
        let of = |me: usize, uneven: f64| {
            let mut r = Racer::default();
            import(&mut r, "rfactor-2", read("rfactor-xml", "rfactor-2", &season(18, me, uneven), "Ines Falk"));
            let all = ratings(&r);
            assert!(all.iter().all(|x| x.source == "game" && x.value.is_some() && x.confidence >= 40), "{all:#?}");
            assert!(shares(&r.games[0]).iter().all(|s| s.value.is_some() && s.way == crate::model::ratings::Way::Calculated));
            all.iter().map(|x| x.value.unwrap()).collect::<Vec<_>>()
        };
        let (fast, middle, slow) = (of(1, 0.002), of(5, 0.006), of(11, 0.014));
        println!("fast {fast:?}\nmiddle {middle:?}\nslow {slow:?}");
        // whoever is as good as the others is in the middle, in everything. Laps that differ by 0.6% are a little better than usual
        assert!(middle.iter().enumerate().all(|(i, v)| (40..=if i == 2 { 66 } else { 60 }).contains(v)), "{middle:?}");
        // nobody in these made-up races is better at passing or defending than their laps are fast, so those two stay near the middle
        assert!([4, 5].iter().all(|i| [&fast, &middle, &slow].iter().all(|x| (40..=60).contains(&x[*i]))), "{fast:?} {middle:?} {slow:?}");
        for i in [0, 1, 2, 3, 6, 7, 8] { assert!(fast[i] > middle[i] && middle[i] > slow[i], "{}: {fast:?} {middle:?} {slow:?}", crate::model::catalog::STATS[i]); }
        assert!([0, 1, 2, 3].iter().all(|i| fast[*i] >= 65 && slow[*i] <= 40), "{fast:?} {slow:?}");
    }

    #[test]
    fn one_race_more_moves_nothing_far_and_a_part_replaces_nothing() {
        let files = season(12, 3, 0.006);
        let mut r = Racer::default();
        let all = |r: &Racer| ratings(r).iter().map(|x| x.value).collect::<Vec<_>>();
        import(&mut r, "rfactor-2", read("rfactor-xml", "rfactor-2", &files[..22], "Ines Falk"));
        let eleven = all(&r);
        let states = import(&mut r, "rfactor-2", read("rfactor-xml", "rfactor-2", &files, "Ines Falk"));
        assert!(states.iter().any(|s| s.0 == "finish-beaten" && matches!(s.1, State::Update | State::Same)), "{states:?}");
        let twelve = all(&r);
        for (a, b) in eleven.iter().zip(&twelve) { if let (Some(a), Some(b)) = (a, b) { assert!(a.abs_diff(*b) <= 5, "{eleven:?} {twelve:?}"); } }
        // the same files again, and later only one of them
        assert!(import(&mut r, "rfactor-2", read("rfactor-xml", "rfactor-2", &files, "Ines Falk")).iter().all(|s| s.1 == State::Same));
        let states = import(&mut r, "rfactor-2", read("rfactor-xml", "rfactor-2", &files[22..], "Ines Falk"));
        assert!(states.iter().filter(|s| s.0.ends_with("-beaten") || s.0 == "average-finish").all(|s| matches!(s.1, State::Older | State::Same)), "{states:?}");
        assert_eq!(all(&r), twelve);
        // what stands behind a value is in the file, and nothing changes by saving and opening
        let text = r.to_text();
        assert!(text.contains("\"sample\": 12.0") && all(&Racer::from_text(&text).unwrap()) == twelve);
    }

    #[test]
    fn assetto_corsa_with_laps() {
        // three cars, ten laps. Ines is 0.6 s behind Tom at the line for four laps and then gets by; Ravi stays far behind
        let laps = |car: usize, times: &[u32], cuts: &[usize]| times.iter().enumerate().map(|(i, t)| format!(r#"{{"lap":{i},"car":{car},"sectors":[40000,30000],"time":{t},"cuts":{},"tyre":"SM"}}"#, u8::from(cuts.contains(&i)))).collect::<Vec<_>>().join(",");
        let race = |tom: &[u32]| format!(r#"{{"track":"ks_monza","number_of_sessions":1,"players":[{{"name":"Ines Falk","car":"ks_porsche_911_gt3_r"}},{{"name":"Tom Arden","car":"ks_porsche_911_gt3_r"}},{{"name":"Ravi Moss","car":"ks_porsche_911_gt3_r"}}],"sessions":[{{"name":"Race","type":3,"lapsCount":10,"laps":[{},{},{}],"lapstotal":[10,10,10],"raceResult":[0,1,2]}}]}}"#,
            laps(0, &[106_600, 100_000, 100_000, 100_000, 98_900, 100_000, 100_100, 100_000, 100_100, 100_000], &[6]), laps(1, tom, &[]), laps(2, &[112_000, 103_000, 103_000, 103_000, 103_000, 103_000, 103_000, 103_000, 103_000, 103_000], &[2, 3]));
        let f = read("ac-results", "assetto-corsa", &[race(&[106_000, 100_000, 100_000, 100_000, 100_000, 100_200, 100_200, 100_200, 100_200, 100_200])], "Ines Falk");
        assert_eq!((n(&f, "pace-beaten"), n(&f, "clean-laps"), n(&f, "laps"), n(&f, "finish-beaten")), (Some((100.0, 0.2)), Some((9.0, -1.0)), Some((10.0, -1.0)), Some((100.0, 0.2))));
        // nobody knows how hard passing is there from two cars
        assert_eq!(n(&f, "pass-rate"), None);
        // a lap without a time stops the clock of that car, and everything else still counts
        let mut broken = race(&[106_000, 100_000, 100_000, 100_000, 100_000, 100_200, 100_200, 100_200, 100_200, 100_200]);
        broken = broken.replace("\"time\":98900", "\"time\":-1").replace("\"time\":112000", "\"time\":99999999999");
        assert_eq!(n(&read("ac-results", "assetto-corsa", &[broken], "Ines Falk"), "pace-beaten"), Some((100.0, 0.2)));
    }

    #[test]
    fn assetto_corsa_competizione_with_laps_classes_and_shared_cars() {
        let line = |id: u32, model: u32, crew: &[&str], laps: usize, total: u32| format!(r#"{{"car":{{"carId":{id},"raceNumber":{id},"carModel":{model},"cupCategory":0,"drivers":[{}]}},"timing":{{"bestLap":100000,"lapCount":{laps},"totalTime":{total}}},"missingMandatoryPitstop":0}}"#, crew.iter().map(|c| format!(r#"{{"firstName":"{c}","lastName":"Falk","playerId":"0"}}"#)).collect::<Vec<_>>().join(","));
        let lines = [line(1, 32, &["Hugo"], 8, 810_000), line(2, 50, &["Tom"], 8, 860_000), line(3, 32, &["Ines", "Kaja"], 8, 830_000), line(4, 50, &["Ravi"], 8, 890_000)].join(",");
        let laps = |car: u32, times: &[(u32, u32, bool)]| times.iter().map(|(d, t, v)| format!(r#"{{"carId":{car},"driverIndex":{d},"laptime":{t},"isValidForBest":{v},"splits":[1,2,3]}}"#)).collect::<Vec<_>>().join(",");
        let all = [laps(1, &[(0, 110_000, true); 1]), laps(1, &[(0, 100_000, true); 7]), laps(3, &[(0, 112_000, true), (0, 102_000, true), (0, 102_000, false), (0, 102_000, true), (0, 102_000, true), (1, 125_000, true), (1, 104_000, true), (1, 104_000, true)]), laps(2, &[(0, 107_000, true); 8]), laps(4, &[(0, 111_000, true); 8])].join(",");
        let server = format!(r#"{{"sessionType":"R","trackName":"spa","sessionResult":{{"isWetSession":1,"leaderBoardLines":[{lines}]}},"laps":[{all}],"penalties":[{{"carId":3,"driverIndex":1,"reason":"Cutting","penalty":"DriveThrough","penaltyValue":3}},{{"carId":2,"driverIndex":0,"reason":"","penalty":"None"}}]}}"#);
        let of = |who: &str| read("acc-results", "assetto-corsa-competizione", std::slice::from_ref(&server), who);
        let ines = of("Ines Falk");
        // a GT4 car was second in the whole field; among the GT3 cars it is her second place, and she drove five laps herself
        assert_eq!((n(&ines, "average-finish"), n(&ines, "average-field"), n(&ines, "laps"), n(&ines, "clean-laps"), n(&ines, "penalties")), (Some((2.0, 1.0)), Some((2.0, 1.0)), Some((5.0, -1.0)), Some((4.0, -1.0)), Some((0.0, -1.0))));
        assert_eq!((n(&ines, "pace-beaten"), n(&of("Kaja Falk"), "penalties"), n(&of("Tom Falk"), "finish-beaten")), (Some((0.0, 0.1)), Some((1.0, -1.0)), Some((100.0, 0.1))));
        assert!(note(&ines, "favourite-track").contains("5 laps"));
        // the game's own form: marks for the laps into and out of the pits, in any order, and the clock at the end of each lap
        let own = |car: u32, start: u32, step: u32, flags: &[u32]| { let mut t = start; flags.iter().map(|f| { t += step + if *f > 0 { 20_000 } else { 0 }; format!(r#"{{"carId":{car},"driverId":0,"lapTime":{},"splits":[1,2,3],"fuel":40,"flags":{f},"timestampMS":{t}}}"#, step + if *f > 0 { 20_000 } else { 0 }) }).rev().collect::<Vec<_>>().join(",") };
        let client = format!(r#"{{"sessionDef":{{"sessionType":10}},"snapShot":{{"isWetSession":0,"leaderBoardLines":[{},{}]}},"laps":[{},{}]}}"#, line(1, 32, &["Hugo"], 9, 0), line(3, 32, &["Ines"], 9, 0), own(1, 5000, 100_000, &[0, 0, 0, 8, 4, 0, 0, 0, 0]), own(3, 5600, 101_000, &[0, 0, 0, 8, 4, 0, 0, 0, 0]));
        let f = read("acc-results", "assetto-corsa-competizione", &[client], "Ines Falk");
        // which laps were valid is not in this form, so nothing is said about clean ones
        assert_eq!((n(&f, "pace-gap"), n(&f, "pace-beaten"), n(&f, "clean-laps")), (None, Some((0.0, 0.1)), None));
    }

    #[test]
    fn iracing_results_know_the_strength_of_the_field() {
        let row = |id: u32, start: u32, end: u32, average: i32, best: i32, inc: i32, rating: i32, class: u32| format!(r#"{{"cust_id":{id},"display_name":"Driver {id}","starting_position":{start},"finish_position":{end},"starting_position_in_class":{start},"finish_position_in_class":{end},"laps_complete":20,"average_lap":{average},"best_lap_time":{best},"incidents":{inc},"oldi_rating":{rating},"newi_rating":{rating},"new_sub_level":300,"car_class_id":{class},"car_name":"MX-5","reason_out":"Running"}}"#);
        let rows = [row(1, 2, 0, 1_010_000, 1_000_000, 0, 2100, 74), row(2, 0, 1, 1_015_000, 990_000, 4, 2500, 74), row(3, 1, 2, 1_030_000, 1_005_000, 4, 1500, 74), row(4, 3, 3, -1, -1, 9, -1, 74), row(5, 0, 0, 900_000, 890_000, 0, 6000, 99)].join(",");
        let quali = [row(1, 0, 2, 0, 1_002_000, 0, 2100, 74), row(2, 0, 0, 0, 992_000, 0, 2500, 74), row(3, 0, 1, 0, 1_000_000, 0, 1500, 74)].join(",");
        let race = format!(r#"{{"subsession_id":7001,"license_category":"Sports Car","start_time":"2026-03-08T19:00:12Z","track":{{"track_name":"Okayama"}},"session_results":[{{"simsession_type_name":"Lone Qualifying","simsession_number":-1,"results":[{quali}]}},{{"simsession_type_name":"Race","simsession_number":0,"results":[{rows}]}}]}}"#);
        let f = read("iracing-results", "iracing", std::slice::from_ref(&race), "1");
        // from third to first of four; the driver without a lap time is still a rival at the finish
        assert_eq!((n(&f, "start-beaten"), n(&f, "finish-beaten"), n(&f, "pace-beaten"), n(&f, "quali-beaten")), (Some((33.3, 0.3)), Some((100.0, 0.3)), Some((100.0, 0.2)), Some((0.0, 0.2))));
        // 2500 and 1500, without the other class and the one without a rating
        assert_eq!((n(&f, "field-strength"), n(&f, "clean-beaten"), n(&f, "steady-beaten")), (Some((2000.0, 1.0)), Some((100.0, 0.3)), Some((100.0, 0.2))));
        // a list of races knows only the size and the strength of the field. In a race of several classes the size says nothing
        let list = r#"[[{"subsession_id":7001,"cust_id":1,"event_type_name":"Race","num_drivers":4,"starting_position":2,"finish_position":0,"laps_complete":20,"incidents":0,"event_strength_of_field":2050,"license_category":"Sports Car","track":{"track_name":"Okayama"}},
            {"subsession_id":7002,"cust_id":1,"event_type_name":"Race","num_drivers":21,"starting_position":10,"finish_position":5,"laps_complete":20,"incidents":2,"event_strength_of_field":1500,"license_category":"Oval","track":{"track_name":"Daytona"}},
            {"subsession_id":7003,"cust_id":1,"event_type_name":"Race","num_drivers":40,"starting_position":30,"finish_position":25,"starting_position_in_class":10,"finish_position_in_class":4,"laps_complete":20,"incidents":2,"license_category":"Sports Car","track":{"track_name":"Sebring"}}]]"#.to_string();
        let f = read("iracing-results", "iracing", &[race, list], "1");
        // 100% with 0.3 and 75% with 1 make 80.8%; the third race is left out
        assert_eq!((n(&f, "finish-beaten"), n(&f, "field-strength"), n(&f, "races"), n(&f, "incidents")), (Some((80.8, 1.3)), Some((1750.0, 2.0)), Some((3.0, -1.0)), Some((4.0, -1.0))));
    }

    #[test]
    fn weaker_conditions_need_variety() {
        let session = |track: &str| Session { what: What::Race, track: track.into(), ..Session::default() };
        let (a, b, c) = (session("Fuji"), session("Spa"), session("Imola"));
        let d = Driver { class: "GT3".into(), ..Driver::default() };
        // always the same track: nothing to compare
        assert_eq!(weaker(&vec![(&a, &d, 0.8, 9); 10]), None);
        // ten races at 80% and ten at 40%: pulled by eight ordinary races at 60% they are 71.1% and 48.9%
        let mut all = vec![(&a, &d, 0.8, 9); 10];
        all.extend(vec![(&b, &d, 0.4, 9); 10]);
        let (v, n) = weaker(&all).unwrap();
        assert!((v - (4.0 + 4.8) / 18.0).abs() < 1e-9 && n == 2, "{v} {n}");
        // one race on a third track says nothing yet, and rain is a condition of its own
        all.push((&c, &d, 0.0, 9));
        assert_eq!(weaker(&all).unwrap().1, 2);
        let (wet, dry) = (Session { wet: Some(true), ..session("Fuji") }, Session { wet: Some(false), ..session("Fuji") });
        assert_eq!(weaker(&[(&wet, &d, 0.2, 9), (&wet, &d, 0.3, 9), (&dry, &d, 0.9, 9), (&dry, &d, 0.8, 9)]).unwrap().1, 2);
    }
}
