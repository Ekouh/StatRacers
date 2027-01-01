//! The nine driver statistics from what the games show, each from 0 to 100. How each is worked out stands in docs/RATINGS.md,
//! and the numbers behind it in `assets/ratings.json`.
//!
//! A measure is one thing a game says, such as the share of rivals beaten in qualifying. A curve turns it into a value, and how
//! many races or laps stand behind it into an amount. The measures of one game are averaged, and the game counts with the
//! largest amount and not with their sum, because they mostly come from the same races. The games are averaged by their amounts,
//! which are limited, so one long career does not drown the others. At last one more vote of 50 is added for what nobody knows:
//! little evidence stays near the middle, and no single race moves a statistic far. What no game shows stays empty.
use super::{catalog::STATS, games::{registry, Game, Stat}, portfolio::{careers, Career}, racer::{GameProfile, Origin, Racer, Reading}, settle::reach, value::{grouped, Value}};
use serde::{Deserialize, Serialize};
use std::{collections::BTreeMap, sync::LazyLock};

/// Points of a curve: what a game shows, and the value it stands for.
type Curve = Vec<(f64, f64)>;

/// One kind of measure: its curves, and how much is needed of it.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Table {
    /// For racing against people, or computer drivers that race seriously.
    sim: Curve,
    /// For arcade games, where the computer lets people win.
    #[serde(default)]
    arcade: Curve,
    /// Less than this says nothing.
    least: f64,
    /// With this much, half of the value is the measure and half the 50 of not knowing.
    half: f64,
    /// Its amount never becomes more than this.
    most: f64,
}

/// A rating a game shows itself, for the one statistic it really measures.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Own {
    games: Vec<String>, stats: Vec<String>, feeds: String,
    #[serde(default)]
    curve: Curve,
    #[serde(default)]
    grades: BTreeMap<String, f64>,
    /// iRacing counts its Safety Rating again in each license, and takes one point away with every promotion. So the license
    /// class (Rookie 0 to Pro 5) and the rating are added.
    #[serde(default)]
    license: bool,
    amount: f64,
    /// Where the public knowledge about its scale is from. It stands in docs/RATINGS.md.
    #[cfg_attr(not(test), allow(dead_code))]
    from: String,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Tables { measures: BTreeMap<String, Table>, own: Vec<Own> }

static TABLES: LazyLock<Tables> = LazyLock::new(|| serde_json::from_str(include_str!("../../assets/ratings.json")).expect("the tables are checked by the tests"));

/// A straight line between the points; before the first and after the last it stays.
fn on(curve: &[(f64, f64)], x: f64) -> f64 {
    let Some(i) = curve.iter().position(|p| x <= p.0) else { return curve.last().map_or(MIDDLE, |p| p.1) };
    if i == 0 { return curve[0].1; }
    let ((a, u), (b, v)) = (curve[i - 1], curve[i]);
    u + (v - u) * (x - a) / (b - a)
}

/// One of the nine: its value, or nothing when the games do not say enough, and why.
#[derive(Clone, Debug, Default, PartialEq, Serialize)]
pub struct Rating {
    pub name: String,
    pub value: Option<u8>,
    /// Where it comes from: `game` (files, services), `picture`, `typed`, or `mixed`. Empty without a value.
    pub source: &'static str,
    /// How much stands behind it, from 0 to 100.
    pub confidence: u8,
    /// What it follows from, or what is missing.
    pub why: String,
    /// What each game says.
    pub parts: Vec<Evidence>,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Evidence { pub game: String, pub title: String, pub text: String, pub value: f64, /** As in `Rating`. */ pub source: &'static str }

/// How one of the nine can be had from one game.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Way {
    /// The game shows a value that is this statistic.
    Direct,
    /// Worked out from what the game's files or a service say.
    Calculated,
    /// Worked out from what stands on its screens.
    Screenshot,
    /// Possible, but something is still missing; `Share::text` says what.
    Needs,
    /// Nothing in this game says anything about it.
    None,
}

/// What one game brings, or could bring, to one of the nine.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Share { pub name: &'static str, pub way: Way, /** From what, or what is missing, in one short line. */ pub text: String, /** What this game alone gives now. */ pub value: Option<u8> }

const MIDDLE: f64 = 50.0;

/// Which common statistics each of the nine is worked out from, in the order of the card. Nothing stands in two lines, except
/// what `TWICE` names; docs/RATINGS.md says why. The tests compare this list with what really happens.
#[cfg(test)]
const FEEDS: [&[&str]; 9] = [
    &["pace-beaten", "pace-gap", "fastest-laps"],
    &["quali-beaten", "quali-gap", "start-beaten", "average-start", "poles", "time-trial-top"],
    &["lap-spread", "steady-beaten"],
    &["finish-beaten", "start-beaten", "average-finish", "average-start", "wins", "podiums", "second-places", "third-places", "top-fives"],
    &["pass-rate", "pass-rate-field", "overtakes", "overtake-attempts"],
    &["hold-rate", "hold-rate-field", "attacks-held", "attacks-faced"],
    &["clean-races", "clean-laps", "incidents", "average-incidents", "penalties", "clean-beaten"],
    &["weaker-beaten"],
    &["late-beaten"],
];
/// Where someone starts is what they reached in qualifying, and what the finish is measured against.
#[cfg(test)]
const TWICE: [&str; 2] = ["start-beaten", "average-start"];

/// Of how far the start is from the middle, so much is expected to be left at the finish. The rest is what people make of a race.
const LASTS: f64 = 0.65;
/// The strength of the field moves a comparison by this much at most.
const STRENGTH: f64 = 25.0;

fn source(r: &Reading) -> &'static str { match r.source.kind { Origin::Typed => "typed", Origin::Picture | Origin::Ai => "picture", _ => "game" } }

/// One thing a game says about one of the nine.
struct Measure { text: String, value: f64, amount: f64, source: &'static str, /** A rating of the game itself. */ own: bool }

/// Everything one game says about one of the nine, and what was too little to count.
#[derive(Default)]
struct Sheet { list: Vec<Measure>, few: String }
impl Sheet {
    /// `n` is what stands behind it, counted in `what`.
    fn add(&mut self, table: &str, arcade: bool, x: f64, n: f64, (what, text, source): (&str, String, &'static str)) -> Option<&mut Measure> {
        let t = &TABLES.measures[table];
        if n < t.least { if self.few.is_empty() { self.few = format!("Needs at least {} {what}, and there are {}.", grouped(t.least), grouped(n.floor())); } return None; }
        let curve = if arcade && !t.arcade.is_empty() { &t.arcade } else { &t.sim };
        self.list.push(Measure { text, value: on(curve, x), amount: (n / t.half).min(t.most), source, own: false });
        self.list.last_mut()
    }
    /// The value of the game alone and its amount.
    fn result(&self) -> Option<(f64, f64)> {
        let all: f64 = self.list.iter().map(|m| m.amount).sum();
        (all > 0.0).then(|| (self.list.iter().map(|m| m.value * m.amount).sum::<f64>() / all, self.list.iter().map(|m| m.amount).fold(0.0, f64::max)))
    }
}

/// A value with the vote for not knowing, and the confidence in it.
fn calm(value: f64, amount: f64) -> (u8, u8) { let c = amount / (amount + 1.0); ((MIDDLE + (value - MIDDLE) * c).round().clamp(0.0, 100.0) as u8, (c * 100.0).round() as u8) }

/// What one career says, looked up by the statistics it has.
struct Facts<'a> { career: Career<'a>, game: Option<&'static Game>, arcade: bool, /** How far a comparison with the others is moved, because they are stronger or weaker than usual. */ shift: f64 }

impl<'a> Facts<'a> {
    fn new(career: Career<'a>) -> Self {
        let game = registry().game(&career.games[0].game);
        let mut f = Self { arcade: game.is_none_or(|g| matches!(g.class.as_str(), "Open world" | "Street and arcade")), career, game, shift: 0.0 };
        // only iRacing says how strong the others were, by the same rating
        if let Some((v, _)) = f.entry("field-strength").and_then(|(_, r)| Some((r.value.as_ref()?.number()?, r))) { if let Some(o) = f.own().find(|o| o.feeds == "Racecraft") { f.shift = (on(&o.curve, v) - MIDDLE).clamp(-STRENGTH, STRENGTH); } }
        f
    }
    /// A statistic only this game has.
    fn entry(&self, key: &str) -> Option<(&'static Stat, &'a Reading)> { self.career.games.iter().find_map(|g| Some((g.stat(key)?, g.entry(key).filter(|e| !e.hidden)?.now.as_ref().filter(|r| !r.is_doubtful() && r.value.is_some())?))) }
    fn own(&self) -> impl Iterator<Item = &'static Own> + use<'a> { let id = self.game.map_or("", |g| &g.id); TABLES.own.iter().filter(move |o| o.games.iter().any(|g| g == id)) }
    /// Two totals from sources that know the same part of the career.
    fn pair(&self, part: &str, whole: &str) -> Option<(f64, f64, &'static str)> {
        let (a, b) = (self.career.total(part)?, self.career.total(whole)?);
        (reach(&a.reading.source) == reach(&b.reading.source) && b.adds > 0.0 && a.adds >= 0.0).then_some((a.adds, b.adds, source(&b.reading)))
    }
    /// A value with what it was worked out from.
    fn made(&self, id: &str) -> Option<(f64, f64, &'a Reading)> { let f = self.career.find(id)?; Some((f.number()?, f.now.sample?, f.now)) }
    /// An average from a screen, with the races of the same screen behind it.
    fn average(&self, id: &str) -> Option<(f64, f64, &'static str)> {
        let f = self.career.find(id)?;
        let n = f.now.sample.or_else(|| self.career.total("races").filter(|r| reach(&r.reading.source) == reach(&f.now.source)).map(|r| r.adds))?;
        Some((f.number()?, n, source(f.now)))
    }
    /// The share of the field behind a place, from the averages a game shows.
    fn share(&self, id: &str) -> Option<(f64, f64, &'static str)> { let ((place, n, from), (field, m, _)) = (self.average(id)?, self.average("average-field")?); (field > 1.0 && (1.0..=field).contains(&place)).then(|| ((field - place) / (field - 1.0) * 100.0, n.min(m), from)) }

    fn sheet(&self, name: &str) -> Sheet {
        let mut s = Sheet::default();
        let sim = !self.arcade;
        let races = "races";
        let noted = |text: String, r: &Reading| (if r.note.is_empty() { text } else { format!("{text}. {}", r.note) }, source(r));
        // a share of rivals, or a gap to the best of them, both moved by the strength of the field
        let field = |s: &mut Sheet, id: &str, table: &str, what: &str, say: &dyn Fn(f64) -> String| -> bool {
            let Some((v, n, r)) = self.made(id) else { return false };
            let (text, from) = noted(say(v), r);
            s.add(table, false, v, n, (what, text, from)).map(|m| m.value = (m.value + self.shift).clamp(0.0, 100.0)).is_some()
        };
        // how often something happens in a race
        let rate = |s: &mut Sheet, id: &str, table: &str, what: &str| {
            let Some((a, n, from)) = self.pair(id, "races").filter(|x| x.0 <= x.1) else { return };
            s.add(table, self.arcade, a / n * 100.0, n, (races, format!("{} {what} in {} races, {:.1}%", grouped(a), grouped(n), a / n * 100.0), from));
        };
        match name {
            "Pace" => {
                let found = field(&mut s, "pace-beaten", "races-beaten", races, &|v| format!("Faster in the race than {v}% of the rivals"));
                field(&mut s, "pace-gap", "lap-gap", races, &|v| if v > 0.0 { format!("{v}% slower than the best of the class") } else { "Usually the fastest of the class".into() });
                if !found { rate(&mut s, "fastest-laps", "fastest-lap-rate", "fastest laps"); }
            }
            "Qualifying" => {
                let found = field(&mut s, "quali-beaten", "races-beaten", "qualifying sessions", &|v| format!("Faster in qualifying than {v}% of the rivals"));
                field(&mut s, "quali-gap", "lap-gap", "qualifying sessions", &|v| if v > 0.0 { format!("{v}% slower than the fastest of the class") } else { "Usually the fastest of the class".into() });
                if !found {
                    // the grid is not always the result of qualifying, so it counts half
                    let started = field(&mut s, "start-beaten", "races-beaten", races, &|v| format!("{v}% of the rivals started behind you"));
                    if !started { if let Some((v, n, from)) = self.share("average-start") { s.add("races-beaten", false, v, n, (races, format!("{v:.1}% of the field started behind you on average"), from)); } }
                    if let Some(m) = s.list.last_mut() { m.amount *= 0.5; } else { rate(&mut s, "poles", "pole-rate", "pole positions"); }
                }
                if let Some(f) = self.career.find("time-trial-top") { if let Some(v) = f.number() { s.add("ranking-top", false, v, 1.0, ("rankings", format!("Among the best {v}% in a ranking of single laps"), source(f.now))); } }
            }
            "Consistency" => {
                if let Some((v, n, r)) = self.made("lap-spread") { let (text, from) = noted(format!("One clean lap differs from the next by {v}%"), r); s.add("lap-spread", false, v, n, ("clean laps in races", text, from)); }
                field(&mut s, "steady-beaten", "races-beaten", races, &|v| format!("More even laps than {v}% of the rivals"));
            }
            "Racecraft" => {
                let start = self.made("start-beaten").map(|x| (x.0, x.1, source(x.2))).or_else(|| self.share("average-start"));
                let finish = self.made("finish-beaten").map(|x| (x.0, x.1, source(x.2))).or_else(|| self.share("average-finish"));
                if !field(&mut s, "finish-beaten", "races-beaten", races, &|v| format!("{v}% of the rivals finished behind you")) {
                    if let Some((v, n, from)) = finish { s.add("races-beaten", false, v, n, (races, format!("{v:.1}% of the field finished behind you on average"), from)); }
                }
                // places won against the grid. Someone who starts in front can win none, and is not worse for it
                if let (Some((g, n, _)), Some((f, m, from))) = (start, finish) {
                    if (n - m).abs() <= 0.2 * m.max(n) { let more = f - (MIDDLE + LASTS * (g - MIDDLE)); s.add("race-gain", false, more, n.min(m), (races, format!("From {g:.0}% of the rivals behind you at the start to {f:.0}% at the finish"), from)); }
                }
                rate(&mut s, "wins", "win-rate", "wins");
                rate(&mut s, "podiums", "podium-rate", "podiums");
                rate(&mut s, "top-fives", "top-five-rate", "finishes in the top five");
            }
            "Overtaking" | "Defending" => {
                let over = name == "Overtaking";
                let (mine, field) = if over { ("pass-rate", "pass-rate-field") } else { ("hold-rate", "hold-rate-field") };
                if let (Some((v, n, r)), Some((f, m, _))) = (self.made(mine), self.made(field)) {
                    // a few chances more at the rate of the others, so that none of three is not "never"
                    let (own, usual) = ((v * n + f * 10.0) / (n + 10.0), f.clamp(1.0, 99.0));
                    let odds = |p: f64| (p / (100.0 - p)).ln();
                    let (text, from) = noted(if over { format!("Used {v}% of the chances to pass, the others {f}%") } else { format!("Held {v}% of the places under pressure, the others {f}%") }, r);
                    s.add("passing-odds", false, odds(own.clamp(1.0, 99.0)) - odds(usual), n.min(m), (if over { "chances to pass" } else { "laps under pressure" }, text, from));
                }
                let (part, whole) = if over { ("overtakes", "overtake-attempts") } else { ("attacks-held", "attacks-faced") };
                if let Some((a, n, from)) = self.pair(part, whole).filter(|x| x.0 <= x.1) { s.add(if over { "attempts-used" } else { "attacks-held" }, false, a / n * 100.0, n, (if over { "overtakes tried" } else { "attacks" }, format!("{} of {} {}", grouped(a), grouped(n), if over { "overtakes worked" } else { "attacks held off" }), from)); }
            }
            "Cleanliness" => {
                rate(&mut s, "clean-races", "clean-share", "clean races");
                if let Some((a, n, from)) = self.pair("clean-laps", "laps").filter(|x| x.0 <= x.1) { s.add("clean-lap-share", false, a / n * 100.0, n, ("laps", format!("{} of {} laps clean, {:.1}%", grouped(a), grouped(n), a / n * 100.0), from)); }
                // only iRacing's points are known well enough to say what many are
                if self.game.is_some_and(|g| g.id == "iracing") {
                    let points = self.pair("incidents", "races").map(|(a, n, from)| (a / n, n, from)).or_else(|| self.average("average-incidents"));
                    if let Some((v, n, from)) = points { s.add("incidents", false, v, n, (races, format!("{v:.1} incident points a race"), from)); }
                }
                if sim { if let Some((a, n, from)) = self.pair("penalties", "races") { s.add("penalties", false, a / n, n, (races, format!("{} penalties in {} races", grouped(a), grouped(n)), from)); } }
                if let Some((v, n, r)) = self.made("clean-beaten") { let (text, from) = noted(format!("Cleaner than {v}% of the rivals"), r); s.add("races-beaten", false, v, n, (races, text, from)); }
            }
            "Adaptability" => {
                field(&mut s, "weaker-beaten", "conditions", "different conditions", &|v| format!("Where you are weaker, {v}% of the rivals still finish behind you"));
                // iRacing rates each kind of racing by itself
                let mut kinds: Vec<(f64, &str, &'static str)> = self.ratings("Racecraft").into_iter().map(|(m, s)| (m.value, s, m.source)).collect();
                kinds.sort_by(|a, b| a.0.total_cmp(&b.0));
                if let Some((v, n)) = weaker(&kinds.iter().map(|k| k.0).collect::<Vec<_>>()) { s.list.push(Measure { text: format!("{} kinds of racing, the weakest is {}", kinds.len(), kinds[0].1), value: v, amount: n, source: kinds[0].2, own: false }); }
            }
            "Endurance" => { field(&mut s, "late-beaten", "long-races-beaten", "long races", &|v| format!("Kept your pace in long races better than {v}% of the rivals")); }
            _ => {}
        }
        s.list.extend(self.ratings(name).into_iter().map(|x| x.0));
        s
    }

    /// The game's own ratings for one of the nine, with their names.
    fn ratings(&self, name: &str) -> Vec<(Measure, &'static str)> {
        self.own().filter(|o| o.feeds == name).flat_map(|o| o.stats.iter().map(move |s| (o, s))).filter_map(|(o, id)| {
            let (stat, r) = self.entry(id)?;
            let (value, shown) = match r.value.as_ref()? {
                Value::Text(t) => (*o.grades.get(t.trim()).or_else(|| o.grades.get(&t.trim().to_uppercase()))?, t.clone()),
                Value::Number(n) if o.license => {
                    // the number alone means something else in each license
                    let (l, class) = self.entry(&id.replace("safety-", "license-"))?;
                    let Some(Value::Text(t)) = &class.value else { return None };
                    (on(&o.curve, l.words.iter().position(|w| w == t)? as f64 + n.clamp(0.0, 4.99)), format!("{t} {n}"))
                }
                Value::Number(n) => (on(&o.curve, *n), grouped(*n)),
            };
            Some((Measure { text: format!("{} {shown}, the game's own rating", stat.name), value, amount: o.amount, source: source(r), own: true }, stat.name.as_str()))
        }).collect()
    }
    fn say(&self, m: &Measure) -> Evidence { Evidence { game: self.career.games[0].key.clone(), title: self.career.title().into(), text: m.text.clone(), value: (m.value * 10.0).round() / 10.0, source: m.source } }
}

/// The weaker half of several kinds of racing, and how much that says. One kind alone is no variety.
fn weaker(sorted: &[f64]) -> Option<(f64, f64)> { let half = &sorted[..sorted.len().div_ceil(2)]; (sorted.len() > 1).then(|| (half.iter().sum::<f64>() / half.len() as f64, (0.75 * (sorted.len() - 1) as f64).min(2.0))) }

/// Games that ask for the same skills.
fn kind(g: Option<&Game>) -> &'static str { match g.map_or("", |g| g.class.as_str()) { "Simulation" | "Motorsport" => "circuit racing", "Rally" => "rally", _ => "open world and arcade racing" } }

/// What each of the nine follows from, and what is missing while it is empty.
const WHY: [(&str, &str); 9] = [
    ("From your usual lap time in races against that of the others.", "Needs race results with lap times, or fastest laps together with races."),
    ("From your best lap in qualifying and where you start.", "Needs qualifying results, or pole positions together with races."),
    ("From how even your clean laps are.", "Needs race results with lap times. Hardly any game shows this on a screen."),
    ("From where you finish against the others, and what you make of your place at the start.", "Needs the number of races together with wins or podiums, or race results."),
    ("From how often you get past a car that is close ahead, against the others in the same races.", "Needs race results with every lap of all drivers. A number of overtakes alone does not say how often you tried."),
    ("From how often you stay ahead of a car that is close behind, against the others in the same races.", "Needs race results with every lap of all drivers."),
    ("From incidents, penalties, track limits and clean races, and the games' own safety ratings.", "Needs clean races, clean laps or incidents together with the totals, or a safety rating."),
    ("From how well your results hold where you are weaker: other tracks, classes, weather or kinds of games.", "Needs results under at least two different conditions, or from two different kinds of games."),
    ("From how your pace holds until the end of long races, against the others.", "Needs results of at least three races of twenty minutes or more, with every lap."),
];

/// The nine in the order of the card.
pub fn ratings(r: &Racer) -> Vec<Rating> {
    let all: Vec<Facts> = careers(r).into_iter().map(Facts::new).collect();
    // how good the results are in each kind of game, for adaptability
    let mut kinds: BTreeMap<&str, (f64, f64, usize, &'static str)> = BTreeMap::new();
    STATS.iter().zip(WHY).map(|(name, (why, missing))| {
        let sheets: Vec<Sheet> = all.iter().map(|f| f.sheet(name)).collect();
        let (mut sum, mut amount) = (0.0, 0.0);
        let mut parts: Vec<Evidence> = Vec::new();
        for (i, (f, s)) in all.iter().zip(&sheets).enumerate() {
            let Some((v, n)) = s.result() else { continue };
            sum += v * n;
            amount += n;
            parts.extend(s.list.iter().map(|m| f.say(m)));
            // a few races more are no other kind of racing yet
            if *name == "Racecraft" && n >= 0.5 { let k = kinds.entry(kind(f.game)).or_insert((0.0, 0.0, i, s.list[0].source)); k.0 += v * n; k.1 += n; }
        }
        if *name == "Adaptability" {
            let mut found: Vec<(f64, &str, usize, &'static str)> = kinds.iter().map(|(k, x)| (x.0 / x.1, *k, x.2, x.3)).collect();
            found.sort_by(|a, b| a.0.total_cmp(&b.0));
            if let Some((v, n)) = weaker(&found.iter().map(|f| f.0).collect::<Vec<_>>()) {
                sum += v * n;
                amount += n;
                parts.push(all[found[0].2].say(&Measure { text: format!("{} kinds of games, the weakest is {}", found.len(), found[0].1), value: v, amount: n, source: found[0].3, own: false }));
            }
        }
        if amount <= 0.0 {
            let few = sheets.into_iter().map(|s| s.few).find(|f| !f.is_empty());
            return Rating { name: (*name).into(), why: few.unwrap_or_else(|| missing.into()), ..Rating::default() };
        }
        let (value, confidence) = calm(sum / amount, amount);
        let from = parts[0].source;
        Rating { name: (*name).into(), value: Some(value), source: if parts.iter().all(|p| p.source == from) { from } else { "mixed" }, confidence, why: if confidence < 50 { format!("{why} Little is known yet, so it stays near 50.") } else { why.into() }, parts }
    }).collect()
}

/// What one game of the driver brings to each of the nine.
pub fn shares(g: &GameProfile) -> Vec<Share> {
    let f = Facts::new(Career::of(g));
    let can = g.rules().map(|r| support(r, &g.platform)).unwrap_or_default();
    STATS.iter().enumerate().map(|(i, name)| {
        let s = f.sheet(name);
        let Some((v, n)) = s.result() else {
            let mut share = can.get(i).cloned().unwrap_or(Share { name, way: Way::None, text: NOTHING.into(), value: None });
            if !s.few.is_empty() { (share.way, share.text) = (Way::Needs, s.few); }
            return share;
        };
        let way = if s.list.iter().all(|m| m.own) { Way::Direct } else if s.list.iter().all(|m| m.source == "picture") { Way::Screenshot } else { Way::Calculated };
        Share { name, way, text: s.list.iter().max_by(|a, b| a.amount.total_cmp(&b.amount)).map(|m| m.text.clone()).unwrap_or_default(), value: Some(calm(v, n).0) }
    }).collect()
}

const NOTHING: &str = "StatRacers knows no source for it in this game.";

/// What the readers of result files can say, in the order of the nine. A reader that is not named here says nothing about them.
const READ: [(&str, [&str; 9]); 4] = [
    ("ac-results", ["From lap times in the race results on this PC", "From best laps in qualifying results on this PC", "From lap times in the race results on this PC", "From your places in the race results on this PC", "From laps begun close behind others in the results on this PC", "From laps begun close ahead of others in the results on this PC", "From cuts of the track in the results on this PC", "From results on different tracks and in different cars", "From the end of long races in the results on this PC"]),
    ("acc-results", ["From lap times in the race results on this PC", "From best laps in qualifying results on this PC", "From lap times in the race results on this PC", "From your places in the race results on this PC", "From laps begun close behind others in the results on this PC", "From laps begun close ahead of others in the results on this PC", "From valid laps and penalties in the results on this PC", "From results on different tracks, in different classes and weather", "From the end of long races in the results on this PC"]),
    ("rfactor-xml", ["From lap times in the race results on this PC", "From best laps in qualifying results on this PC", "From lap times in the race results on this PC", "From start and finish in the race results on this PC", "From laps begun close behind others in the results on this PC", "From laps begun close ahead of others in the results on this PC", "From contacts and penalties in the race results on this PC", "From results on different tracks and in different classes", "From the end of long races in the results on this PC"]),
    ("iracing-results", ["From average race laps in single races you download", "From qualifying and the grid in results you download", "From average and best laps in single races you download", "From start and finish in the results you download", "", "", "From incident points in the results you download", "From results on different tracks and in different cars", ""]),
];

/// What a game could bring to each of the nine, from what the game list knows about it. Files are only on a PC.
pub fn support(game: &Game, platform: &str) -> Vec<Share> {
    let pc = platform.is_empty() || platform == "PC";
    let here = |s: &&Stat| platform.is_empty() || s.platforms.is_empty() || s.platforms.iter().any(|p| p == platform);
    let listed = |id: &str| game.statistics.iter().filter(here).find(|s| s.id == id || s.common.as_deref() == Some(id));
    let shown = |ids: &[&str]| ids.iter().all(|id| listed(id).is_some_and(|s| s.checked));
    let there = |ids: &[&str]| ids.iter().all(|id| listed(id).is_some());
    // whether it was seen, and its name. iRacing has one for each kind of racing: then what all their names begin with
    let own = |name: &str| {
        let all: Vec<&Stat> = TABLES.own.iter().filter(|o| o.feeds == name && o.games.contains(&game.id)).flat_map(|o| &o.stats).filter_map(|s| listed(s)).collect();
        let first = *all.iter().find(|s| s.checked).or(all.first())?;
        let common: Vec<&str> = first.name.split(' ').enumerate().take_while(|(i, w)| all.iter().all(|s| s.name.split(' ').nth(*i) == Some(w))).map(|(_, w)| w).collect();
        Some((first.checked, if common.is_empty() { first.name.clone() } else { common.join(" ") }))
    };
    let from = if game.files.iter().any(|f| f == "iracing-results") { "you download" } else { "on this PC" };
    // from screens: what has to be there together, and what to say when it was seen or is only offered
    let screen = |name: &str| -> Option<(Way, String)> {
        let sets: &[(&[&str], &str)] = match name {
            "Pace" => &[(&["fastest-laps", "races"], "fastest laps together with races")],
            "Qualifying" => &[(&["poles", "races"], "pole positions together with races")],
            "Racecraft" => &[(&["wins", "races"], "races together with wins"), (&["podiums", "races"], "races together with podiums")],
            "Cleanliness" => &[(&["average-incidents", "races"], "incidents together with races"), (&["clean-races", "races"], "clean races together with all races"), (&["clean-laps", "laps"], "clean laps together with all laps")],
            _ => &[],
        };
        sets.iter().find(|(ids, _)| shown(ids)).map(|(_, t)| (Way::Screenshot, format!("From the number of {t} on its screens"))).or_else(|| sets.iter().find(|(ids, _)| there(ids)).map(|(_, t)| (Way::Needs, format!("Needs the number of {t}"))))
    };
    let mut out: Vec<Share> = STATS.iter().enumerate().map(|(i, name)| {
        let read = READ.iter().find(|r| pc && game.files.iter().any(|f| f == r.0)).map(|r| r.1[i]).filter(|t| !t.is_empty());
        let (way, text) = match (own(name).filter(|(seen, _)| *seen), read) {
            (Some((_, s)), Some(_)) => (Way::Direct, format!("From the game's own {s}, and from results {from}")),
            (Some((_, s)), None) => (Way::Direct, format!("From the game's own {s}")),
            (None, Some(t)) => (Way::Calculated, t.to_string()),
            (None, None) if *name == "Cleanliness" && game.services.iter().any(|s| s == "garage61") => (Way::Calculated, "From clean laps at Garage 61".into()),
            _ => screen(name).or_else(|| own(name).map(|(_, s)| (Way::Needs, format!("Needs its {s}, if your version shows it")))).unwrap_or((Way::None, NOTHING.into())),
        };
        Share { name, way, text, value: None }
    }).collect();
    // results in one kind of game become a comparison with the first game of another kind
    if out[7].way == Way::None && out[3].way != Way::None { (out[7].way, out[7].text) = (Way::Needs, "Needs results in a second kind of game to compare with".into()); }
    out
}

/// The nine as they stand on the card: from the games where those say something and the driver has not taken a statistic over,
/// else what the driver had set. Nothing when the games are not in charge. `all` are the `ratings` of the same games.
pub fn levels(r: &Racer, all: &[Rating]) -> Option<[Option<u8>; 9]> {
    if !r.nine.by_games() || r.nine.own.len() != STATS.len() { return None; }
    Some(std::array::from_fn(|i| all[i].value.filter(|_| !r.nine.fixed.contains(&i)).or(r.nine.own[i])))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::{racer::{Entry, Nine}, value::Value};

    fn game(id: &str, values: &[(&str, f64, &str)]) -> GameProfile { GameProfile { key: id.into(), game: id.into(), entries: values.iter().map(|(k, v, u)| Entry { key: (*k).into(), now: Some(Reading { value: Some(Value::Number(*v)), unit: (*u).into(), ..Reading::default() }), ..Entry::default() }).collect(), ..GameProfile::default() } }
    fn solar() -> GameProfile { game("test-drive-unlimited-solar-crown", &[("races", 1495.0, ""), ("wins", 1057.0, ""), ("second-places", 229.0, ""), ("third-places", 76.0, "")]) }

    #[test]
    fn the_driver_keeps_the_last_word() {
        let mut r = Racer { games: vec![solar()], ..Racer::default() };
        let levels = |r: &Racer| levels(r, &ratings(r));
        assert_eq!(levels(&r), None, "a card of earlier days is not touched");
        r.nine = Nine { mode: "games".into(), own: vec![Some(1), None, Some(3), Some(4), None, None, Some(7), Some(8), Some(9)], fixed: vec![] };
        let l = levels(&r).unwrap();
        assert_eq!((l[0], l[1], l[3].is_some_and(|v| v > 60), l[8]), (Some(1), None, true, Some(9)));
        r.nine.fixed = vec![3];
        assert_eq!(levels(&r).unwrap()[3], Some(4));
        r.nine.mode = "hand".into();
        assert_eq!(levels(&r), None);
    }

    /// A game with everything StatRacers can work out from files, for a driver who is a little better than the others.
    fn full(id: &str) -> GameProfile {
        let values = [("races", 200.0, 0.0), ("wins", 20.0, 0.0), ("podiums", 60.0, 0.0), ("top-fives", 90.0, 0.0), ("poles", 20.0, 0.0), ("fastest-laps", 20.0, 0.0), ("laps", 4000.0, 0.0), ("clean-laps", 3600.0, 0.0), ("clean-races", 100.0, 0.0), ("incidents", 900.0, 0.0), ("penalties", 20.0, 0.0),
            ("average-start", 9.0, 200.0), ("average-finish", 8.0, 200.0), ("average-field", 21.0, 200.0), ("average-incidents", 4.5, 200.0), ("time-trial-top", 20.0, 0.0), ("overtakes", 300.0, 0.0), ("overtake-attempts", 600.0, 0.0), ("attacks-held", 300.0, 0.0), ("attacks-faced", 500.0, 0.0),
            ("pace-beaten", 60.0, 200.0), ("pace-gap", 1.5, 200.0), ("quali-beaten", 60.0, 90.0), ("quali-gap", 1.2, 90.0), ("start-beaten", 60.0, 200.0), ("finish-beaten", 65.0, 200.0), ("lap-spread", 0.7, 3000.0), ("steady-beaten", 60.0, 200.0), ("pass-rate", 30.0, 300.0), ("pass-rate-field", 25.0, 300.0), ("hold-rate", 80.0, 300.0), ("hold-rate-field", 75.0, 300.0), ("clean-beaten", 60.0, 200.0), ("weaker-beaten", 55.0, 12.0), ("late-beaten", 60.0, 30.0)];
        let mut g = game(id, &values.map(|v| (v.0, v.1, "")));
        for (e, v) in g.entries.iter_mut().zip(values) { let n = e.now.as_mut().unwrap(); n.source.kind = Origin::Game; if v.2 > 0.0 { n.sample = Some(v.2); } }
        g
    }
    fn without(g: &GameProfile, ids: &[&str]) -> GameProfile { let mut g = g.clone(); g.entries.retain(|e| !ids.contains(&e.key.as_str())); g }
    fn alone(g: &GameProfile) -> Vec<Rating> { ratings(&Racer { games: vec![g.clone()], ..Racer::default() }) }
    fn at(all: &[Rating], name: &str) -> (Option<u8>, u8) { let r = all.iter().find(|r| r.name == name).unwrap(); (r.value, r.confidence) }
    fn nine(g: &GameProfile) -> Vec<Option<u8>> { alone(g).iter().map(|r| r.value).collect() }

    #[test]
    fn arcade_totals_become_racecraft_as_calculated_by_hand() {
        // 1057 of 1495 are 70.70%: between 70 (80) and 90 (90) that is 80.35. 1362 are 91.10%: between 90 (80) and 98 (90)
        // that is 81.38. Both have the full amount of 4, so 80.87 has a weight of 4 against 1 for not knowing: 74.7
        let all = alone(&solar());
        assert_eq!(at(&all, "Racecraft"), (Some(75), 80));
        assert_eq!(all[3].parts.iter().map(|p| (p.text.as_str(), p.value)).collect::<Vec<_>>(), [("1,057 wins in 1,495 races, 70.7%", 80.4), ("1,362 podiums in 1,495 races, 91.1%", 81.4)]);
        assert!(all[3].source == "typed" && all.iter().enumerate().all(|(i, r)| i == 3 || (r.value.is_none() && r.confidence == 0 && r.why.starts_with("Needs"))));
        // many races alone are no merit
        let busy = |races: f64, wins: f64| at(&alone(&game("nfs-heat", &[("races", races, ""), ("wins", wins, "")])), "Racecraft").0.unwrap();
        assert!(busy(5000.0, 100.0) < busy(100.0, 60.0) && busy(5000.0, 0.0) < 30);
        // and too few say nothing, which is said
        let few = &alone(&game("nfs-heat", &[("races", 12.0, ""), ("wins", 12.0, "")]))[3];
        assert_eq!((few.value, few.why.as_str()), (None, "Needs at least 20 races, and there are 12."));
    }

    #[test]
    fn results_against_a_field_as_calculated_by_hand() {
        let g = without(&full("rfactor-2"), &["wins", "podiums", "top-fives"]);
        let all = alone(&g);
        // finish: 65% is 59 on the curve. Start 60% lets 56.5% expect, so 8.5 more is 50 + 15 x 0.85 = 62.75. Both amounts are 6:
        // 60.875, with one vote of 50 in seven that is 59.3
        assert_eq!(at(&all, "Racecraft"), (Some(59), 86));
        // pace: 56, and 1.5% behind the best is 63.5; 59.75 becomes 58.4
        assert_eq!(at(&all, "Pace"), (Some(58), 86));
        // passes: 30% and 25%: with ten chances of the others that is 29.84%, and ln(.2984/.7016) - ln(.25/.75) = 0.2436, so 54.87;
        // 300 of 600 are 50%: 55 + 13 x 5/15 = 59.33. Both amounts are 4, so 57.1 becomes 55.7
        assert_eq!(at(&all, "Overtaking"), (Some(56), 80));
        // long races: 56 with an amount of 5
        assert_eq!(at(&all, "Endurance"), (Some(55), 83));
        assert!(all.iter().all(|r| r.source == "game" && r.value.is_some_and(|v| (50..70).contains(&v))), "{all:?}");
    }

    #[test]
    fn no_evidence_counts_for_two_statistics() {
        let mut seen: BTreeMap<&str, usize> = BTreeMap::new();
        for id in FEEDS.iter().flat_map(|f| f.iter()) { assert!(registry().common(id).is_some(), "{id}"); *seen.entry(id).or_default() += 1; }
        for (id, n) in &seen { assert!(*n == 1 || TWICE.contains(id), "{id}"); }
        for c in &registry().common { assert!(!c.made || seen.contains_key(c.id.as_str()), "{} is worked out for nothing", c.id); }
        // what is written there is what happens: changing one value changes only the statistics it is listed for. The other
        // games miss what goes first, so that the values in second place come in
        let first = ["pace-beaten", "quali-beaten", "quali-gap", "finish-beaten"];
        let games = [full("iracing"), without(&full("iracing"), &first), without(&full("iracing"), &[&first[..], &["start-beaten", "podiums", "incidents"]].concat()), without(&full("iracing"), &[&first[..], &["start-beaten", "average-start", "podiums", "incidents"]].concat())];
        let mut moved: BTreeMap<String, Vec<usize>> = BTreeMap::new();
        for mut g in games {
            if g.entry("podiums").is_none() { for id in ["second-places", "third-places"] { let mut e = g.entry("wins").unwrap().clone(); e.key = id.into(); g.entries.push(e); } }
            let before = alone(&g);
            for i in 0..g.entries.len() {
                let mut h = g.clone();
                let n = h.entries[i].now.as_mut().unwrap();
                n.value = Some(Value::Number(n.value.as_ref().unwrap().number().unwrap() * 0.6));
                let now = alone(&h);
                let sums = |r: &Rating| r.parts.iter().map(|p| p.value).sum::<f64>();
                for k in (0..9).filter(|k| (sums(&before[*k]) - sums(&now[*k])).abs() > 0.05) { let m = moved.entry(h.entries[i].key.clone()).or_default(); if !m.contains(&k) { m.push(k); } }
            }
        }
        for (id, at) in &moved {
            // what everything is divided by
            if ["races", "laps", "average-field"].contains(&id.as_str()) { continue; }
            for k in at { assert!(FEEDS[*k].contains(&id.as_str()), "{id} moves {}", STATS[*k]); }
        }
        for (k, ids) in FEEDS.iter().enumerate() { for id in *ids { assert!(moved.get(*id).is_some_and(|m| m.contains(&k)), "{id} does nothing for {}", STATS[k]); } }
    }

    #[test]
    fn little_evidence_stays_near_the_middle_and_one_race_moves_little() {
        let after = |races: f64, beaten: f64| { let mut g = game("rfactor-2", &[("finish-beaten", beaten, ""), ("pace-beaten", beaten, "")]); for e in &mut g.entries { let n = e.now.as_mut().unwrap(); (n.sample, n.source.kind) = (Some(races), Origin::Game); } nine(&g)[3] };
        assert_eq!(after(4.0, 100.0), None);
        // someone who always wins: slowly up, and never by a leap
        let all: Vec<u8> = (5..200).map(|n| after(f64::from(n), 100.0).unwrap()).collect();
        assert!(all[0] < 70 && all.windows(2).all(|w| w[1] >= w[0] && w[1] - w[0] <= 3) && *all.last().unwrap() == 89, "{all:?}");
        // the worst race after n good ones, and the best after n bad ones
        for n in 5..200 { let n = f64::from(n); for (was, last) in [(80.0, 0.0), (20.0, 100.0)] { let (a, b) = (after(n, was).unwrap(), after(n + 1.0, (was * n + last) / (n + 1.0)).unwrap()); assert!(a.abs_diff(b) <= 5, "{n}: {a} {b}"); } }
    }

    #[test]
    fn stronger_fields_count_for_more_and_only_where_they_are_known() {
        let mut g = without(&full("iracing"), &["wins", "podiums", "top-fives"]);
        let usual = nine(&g);
        let strength = |g: &mut GameProfile, v: f64| { g.entries.retain(|e| e.key != "field-strength"); g.entries.push(Entry { key: "field-strength".into(), now: Some(Reading { value: Some(Value::Number(v)), sample: Some(50.0), source: super::super::racer::Source { kind: Origin::Game, ..Default::default() }, ..Reading::default() }), ..Entry::default() }); };
        strength(&mut g, 2000.0);
        assert_eq!(nine(&g), usual);
        strength(&mut g, 4500.0);
        let strong = nine(&g);
        assert!(strong[0] > usual[0] && strong[3] > usual[3] && strong[6] == usual[6]);
        strength(&mut g, 900.0);
        assert!(nine(&g)[0] < usual[0]);
    }

    #[test]
    fn the_games_own_ratings_count_for_what_they_measure() {
        let words = |id: &str, values: &[(&str, &str)]| { let mut g = game(id, &[]); g.entries = values.iter().map(|(k, v)| Entry { key: (*k).into(), now: Some(Reading { value: Some(v.parse::<f64>().map_or(Value::Text((*v).into()), Value::Number)), ..Reading::default() }), ..Entry::default() }).collect(); g };
        let of = |g: &GameProfile, name: &str| at(&alone(g), name).0;
        // S in Gran Turismo 7: 79 with an amount of 2 is 69.3
        let gt = words("gran-turismo-7", &[("sportsmanship-rating", "S"), ("driver-rating", "A")]);
        assert_eq!((of(&gt, "Cleanliness"), of(&gt, "Racecraft"), of(&gt, "Pace")), (Some(69), Some(63), None));
        assert_eq!(shares(&gt).iter().map(|s| s.way).collect::<Vec<_>>()[6], Way::Direct);
        // the same number in a higher license is more, and without the license it says nothing
        let sr = |license: &str| of(&words("iracing", &[("safety-oval", "3.0"), ("license-oval", license)]), "Cleanliness");
        assert!(sr("A") > sr("C") && sr("C") > sr("Rookie"));
        assert_eq!(of(&words("iracing", &[("safety-oval", "3.0")]), "Cleanliness"), None);
        // the rating of one kind of racing for Racecraft, two kinds for Adaptability too
        assert_eq!(of(&words("iracing", &[("irating-oval", "2000")]), "Adaptability"), None);
        let two = words("iracing", &[("irating-oval", "3500"), ("irating-sports-car", "1350")]);
        assert_eq!((of(&two, "Racecraft"), of(&two, "Adaptability")), (Some(55), Some(45)));
        // a rating whose scale nobody has published is kept, and used for nothing
        assert!(nine(&words("forza-motorsport", &[("driver-rating", "3200")])).iter().all(Option::is_none));
        // every rating named in the tables is in the list of its games, with the same grades
        for o in &TABLES.own {
            assert!(STATS.contains(&o.feeds.as_str()) && o.from.starts_with("https://") && o.curve.is_empty() != o.grades.is_empty() && (0.5..=3.0).contains(&o.amount));
            assert!(o.curve.windows(2).all(|w| w[0].0 < w[1].0 && w[0].1 < w[1].1));
            for g in &o.games {
                let g = registry().game(g).unwrap_or_else(|| panic!("{g}"));
                let stats: Vec<&Stat> = o.stats.iter().filter_map(|s| g.stat(s)).collect();
                assert!(!stats.is_empty(), "{}", g.id);
                for s in stats { assert!(s.words.iter().all(|w| o.grades.contains_key(w)), "{}: {}", g.id, s.id); assert!(s.words.is_empty() || o.grades.keys().all(|k| s.words.contains(k)), "{}: {}", g.id, s.id); }
            }
        }
    }

    #[test]
    fn a_second_kind_of_game_shows_how_adaptable_someone_is() {
        let sim = game("iracing", &[("races", 300.0, ""), ("wins", 12.0, ""), ("podiums", 45.0, "")]);
        let both = ratings(&Racer { games: vec![solar(), sim.clone()], ..Racer::default() });
        // iRacing: 4% wins are 45 and 15% podiums 50, so 47.5 is the weaker of two kinds. With an amount of 0.75 that is 48.9
        assert_eq!((at(&both, "Adaptability"), both[7].parts[0].title.as_str(), both[7].parts[0].text.as_str()), ((Some(49), 43), "iRacing", "2 kinds of games, the weakest is circuit racing"));
        // the average of the two, and more certain than either: 64.2 of 8 parts and one of 50
        assert_eq!(at(&both, "Racecraft"), (Some(63), 89));
        // two games of the same kind are no variety
        assert_eq!(at(&ratings(&Racer { games: vec![solar(), game("nfs-heat", &[("races", 100.0, ""), ("wins", 50.0, "")])], ..Racer::default() }), "Adaptability").0, None);
        // one long career does not drown the others
        let mut long = sim;
        long.entries[0].now.as_mut().unwrap().value = Some(Value::Number(30_000.0));
        long.entries[1].now.as_mut().unwrap().value = Some(Value::Number(1200.0));
        long.entries[2].now.as_mut().unwrap().value = Some(Value::Number(4500.0));
        assert_eq!(at(&ratings(&Racer { games: vec![solar(), long], ..Racer::default() }), "Racecraft"), (Some(63), 89));
    }

    #[test]
    fn absurd_values_never_leave_the_scale() {
        for v in [0.0, -5.0, 1e-9, 1e12, f64::MAX] {
            for id in ["iracing", "rfactor-2", "nfs-heat", "gran-turismo-7"] {
                let mut g = full(id);
                for e in &mut g.entries { let n = e.now.as_mut().unwrap(); n.value = Some(Value::Number(v)); }
                assert!(alone(&g).iter().all(|r| r.value.is_none_or(|v| v <= 100) && r.confidence <= 100 && r.parts.iter().all(|p| p.value.is_finite())), "{id} {v}");
                let mut g = full(id);
                for e in &mut g.entries { e.now.as_mut().unwrap().sample = Some(v); }
                alone(&g);
            }
        }
        // more wins than races cannot be, and what was hidden or not read clearly does not count
        assert_eq!(nine(&game("nfs-heat", &[("races", 100.0, ""), ("wins", 120.0, "")]))[3], None);
        let mut g = solar();
        for e in &mut g.entries { e.hidden = true; }
        assert!(nine(&g).iter().all(Option::is_none));
        let mut g = solar();
        for e in &mut g.entries { e.now.as_mut().unwrap().sure = 60; }
        assert!(nine(&g).iter().all(Option::is_none));
    }

    #[test]
    fn what_a_game_can_give_depends_on_the_platform_and_is_said_plainly() {
        let of = |id: &str, platform: &str| support(registry().game(id).unwrap(), platform);
        let ways = |id: &str, platform: &str| of(id, platform).iter().map(|s| s.way).collect::<Vec<_>>();
        use Way::{Calculated as C, Direct as D, Needs as N, None as O, Screenshot as S};
        assert_eq!(ways("rfactor-2", "PC"), [C; 9]);
        // the files are only on a PC, the game's own ratings are everywhere
        assert_eq!((ways("assetto-corsa-competizione", "PC"), ways("assetto-corsa-competizione", "Xbox")), (vec![D, C, D, D, C, C, D, C, C], vec![D, N, D, D, O, O, D, N, O]));
        assert_eq!(ways("iracing", "PC"), [C, C, C, D, O, O, D, C, O]);
        assert_eq!(ways("gran-turismo-7", "PlayStation"), [N, N, O, D, O, O, D, N, O]);
        assert_eq!(ways("test-drive-unlimited-solar-crown", "PC"), [O, O, O, S, O, O, O, N, O]);
        // several ratings of one kind are named by what they have in common, not by the last of them
        assert_eq!([3, 6].map(|i| of("iracing", "PC")[i].text.clone()), ["From the game's own iRating, and from results you download", "From the game's own Safety Rating, and from results you download"]);
        assert_eq!(of("le-mans-ultimate", "PC")[3].text, "From the game's own Driver Rank, and from results on this PC");
        for g in &registry().games {
            for p in &g.platforms {
                let all = of(&g.id, p);
                assert_eq!(all.iter().map(|s| s.name).collect::<Vec<_>>(), STATS, "{}", g.id);
                for s in all { assert!(!s.text.is_empty() && s.text.chars().count() <= 90 && s.value.is_none() && (s.way == O) == (s.text == NOTHING), "{}: {}", g.id, s.text); }
            }
        }
        assert_eq!(shares(&solar()).iter().map(|s| (s.way, s.value)).collect::<Vec<_>>()[3], (C, Some(75)));
        // a game of the person's own, and one only a newer version knows
        for g in [GameProfile { key: "x".into(), name: "Kart League".into(), ..GameProfile::default() }, GameProfile { key: "y".into(), game: "a game of the future".into(), ..GameProfile::default() }] { assert_eq!(shares(&g).len(), 9); }
    }

    #[test]
    fn sixty_full_games_are_no_effort() {
        let games: Vec<GameProfile> = registry().games.iter().take(60).map(|g| { let mut p = full(&g.id); for i in p.entries.len()..60 { p.entries.push(Entry { key: format!("own-{i}"), label: format!("Thing {i}"), ..p.entries[0].clone() }); } p }).collect();
        let r = Racer { games, ..Racer::default() };
        let all = || { let x = ratings(&r); (super::super::portfolio::portfolio(&r).games, x.len(), r.games.iter().map(|g| shares(g).len()).sum::<usize>()) };
        // the names are prepared once
        let start = std::time::Instant::now();
        assert_eq!(all(), (60, 9, 540));
        println!("the first time: {:?}", start.elapsed());
        let start = std::time::Instant::now();
        all();
        let took = start.elapsed();
        println!("60 games with 60 values: {took:?}");
        // without optimizing it takes about ten times as long as in the finished program
        assert!(took.as_millis() < 1000, "{took:?}");
    }

    /// The three tables of docs/RATINGS.md.
    fn tables() -> [String; 3] {
        let curve = |c: &Curve| c.iter().map(|p| format!("{} → {}", p.0, p.1)).collect::<Vec<_>>().join(", ");
        let mut a = "| Measure | Curve | At least | Half certain with | Highest amount |\n|---|---|---|---|---|\n".to_string();
        for (id, t) in &TABLES.measures { a += &format!("| {id} | {}{} | {} | {} | {} |\n", curve(&t.sim), if t.arcade.is_empty() { String::new() } else { format!("<br>Arcade: {}", curve(&t.arcade)) }, t.least, t.half, t.most); }
        let mut b = "| Game | Rating | Counts for | Curve | Amount | Scale from |\n|---|---|---|---|---|---|\n".to_string();
        for o in &TABLES.own {
            let games: Vec<&Game> = o.games.iter().map(|g| registry().game(g).unwrap()).collect();
            let mut names: Vec<&str> = o.stats.iter().filter_map(|s| games.iter().find_map(|g| g.stat(s))).map(|s| s.name.as_str()).collect();
            names.dedup();
            let grades = { let mut g: Vec<_> = o.grades.iter().collect(); g.sort_by(|a, b| a.1.total_cmp(b.1)); g.iter().map(|(k, v)| format!("{k} → {v}")).collect::<Vec<_>>().join(", ") };
            b += &format!("| {} | {} | {} | {}{} | {} | <{}> |\n", games.iter().map(|g| g.name.as_str()).collect::<Vec<_>>().join(", "), names.join(", "), o.feeds, if o.license { "License class and rating together: " } else { "" }, if o.curve.is_empty() { grades } else { curve(&o.curve) }, o.amount, o.from);
        }
        let mut c = format!("| Game | {} |\n|---{}|\n", STATS.join(" | "), "|---".repeat(9));
        let word = |w: Way| match w { Way::Direct => "Own", Way::Calculated => "Worked out", Way::Screenshot => "Picture", Way::Needs => "Needs more", Way::None => "-" };
        for g in &registry().games {
            let first = if g.platforms.iter().any(|p| p == "PC") { "PC" } else { g.platforms.first().map_or("", String::as_str) };
            let other: Vec<Vec<Share>> = g.platforms.iter().filter(|p| *p != first).map(|p| support(g, p)).collect();
            c += &format!("| {} | {} |\n", g.name, support(g, first).iter().enumerate().map(|(i, s)| format!("{}{}", word(s.way), if other.iter().any(|o| o[i].way != s.way) { "*" } else { "" })).collect::<Vec<_>>().join(" | "));
        }
        [a, b, c]
    }
    const DOC: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/docs/RATINGS.md");
    fn with_tables(old: &str) -> String {
        let (from, to) = ("<!-- made by the test write_the_tables, do not change by hand -->\n", "<!-- end -->");
        let mut out = String::new();
        let mut rest = old;
        for t in tables() { let (before, after) = rest.split_once(from).unwrap(); out += &format!("{before}{from}{t}"); rest = &after[after.find(to).unwrap()..]; }
        out + rest
    }

    /// The public source comes without docs/; there is nothing to compare then.
    #[test]
    fn the_document_says_what_the_code_does() { let Ok(old) = std::fs::read_to_string(DOC) else { return }; let old = old.replace("\r\n", "\n"); assert!(with_tables(&old) == old, "run: cargo test --lib write_the_tables -- --ignored"); }

    /// Writes the tables in docs/RATINGS.md again. To be run after a change in the game list or the curves.
    #[test]
    #[ignore = "changes docs/RATINGS.md"]
    fn write_the_tables() { let old = std::fs::read_to_string(DOC).unwrap().replace("\r\n", "\n"); std::fs::write(DOC, with_tables(&old)).unwrap(); }

    #[test]
    fn the_tables_rise_and_stay_on_the_scale() {
        for (name, t) in &TABLES.measures {
            let falls = ["lap-gap", "lap-spread", "ranking-top", "incidents", "penalties"].contains(&name.as_str());
            for c in [&t.sim, &t.arcade].into_iter().filter(|c| !c.is_empty()) { assert!(c.windows(2).all(|w| w[0].0 < w[1].0 && (w[0].1 < w[1].1) != falls) && c.iter().all(|p| (0.0..=100.0).contains(&p.1)), "{name}"); }
            assert!(!t.sim.is_empty() && t.least > 0.0 && t.half >= t.least / 2.0 && (1.0..=6.0).contains(&t.most), "{name}");
        }
    }
}
