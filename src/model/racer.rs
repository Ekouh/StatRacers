//! The person behind the card: who they are, the games they play and what they reached in each of them.
//! It lives in a file of its own beside the profile (`Lily.txt` and `Lily.games.json`), so that profiles still open in every
//! older version. Lines a newer version may add are kept (`more`), and a file that cannot be understood is never overwritten.
use super::{catalog::{FORMER_MAX, MAX_LEVEL, STATS}, games::{registry, Game, Stat, DISCIPLINES, PLATFORMS}, normal::{Learned, Names}, value::{convert, Kind, Value, MOST}};
use serde::{Deserialize, Serialize};
use serde_json::Map;
use std::{collections::BTreeMap, sync::{Mutex, PoisonError}};

/// The newest form of the file this version reads and writes.
pub const FORMAT: u32 = 2;
/// Versions before the lists grew cut off everything above this many games. Files within it keep the old number and still open there.
const OLD_GAMES: usize = 60;
const OLD_ENTRIES: usize = 200;
const OLD_OTHERS: usize = 12;

/// Longest texts and lists, so that a damaged or malicious file cannot fill the screen or the memory.
#[derive(Serialize)]
pub struct Limits { alias: usize, line: usize, label: usize, /** The name of a statistic of one's own. Games write long ones. */ pub stat: usize, text: usize, note: usize, lines: usize, pub games: usize, pub entries: usize, others: usize, pub picks: usize }
pub const LIMITS: Limits = Limits { alias: 32, line: 60, label: 40, stat: 64, text: 48, note: 300, lines: 12, games: 150, entries: 300, others: 40, picks: 9 };

/// Below this, a value is offered but not chosen, and the person is asked to look.
pub const SURE: u8 = 80;

type More = Map<String, serde_json::Value>;

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Racer {
    pub version: u32,
    /// Gamertag or online name.
    pub alias: String,
    pub platforms: Vec<String>,
    pub disciplines: Vec<String>,
    /// What the driver is proud of, whatever the game.
    pub accomplishments: Vec<String>,
    /// Anything else, with a name the person chose.
    pub custom: Vec<Line>,
    pub games: Vec<GameProfile>,
    pub card: Card,
    /// Whether the games set the nine driver statistics.
    #[serde(skip_serializing_if = "Nine::is_untouched")]
    pub nine: Nine,
    /// The same for the former nine, from a file made before 2.2.5. Kept for those versions, like the old lines in the profile.
    #[serde(skip_serializing_if = "Former::is_untouched")]
    pub levels: Former,
    #[serde(flatten)]
    pub more: More,
}

/// Who sets the nine driver statistics: the driver, or what the games show.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Nine {
    /// Empty until the first import, then `games` or `hand`.
    pub mode: String,
    /// What the driver set themselves, from 0 to 100, or nothing. It stands on the card where the games say nothing, and comes
    /// back exactly when the driver takes over.
    pub own: Vec<Option<u8>>,
    /// Places of the statistics the driver has taken over although the games could set them.
    pub fixed: Vec<usize>,
}
impl Nine {
    fn is_untouched(&self) -> bool { *self == Self::default() }
    pub fn by_games(&self) -> bool { self.mode == "games" }
}

/// `Nine` as versions before 2.2.5 kept it, for other statistics from 0 to 20.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Former { mode: String, own: Vec<u8>, fixed: Vec<usize> }
impl Former {
    /// The places of the statistics that are still there: before, and now.
    const LASTING: [(usize, usize); 3] = [(3, 4), (4, 2), (5, 7)];
    fn is_untouched(&self) -> bool { *self == Self::default() }
    fn now(&self) -> Nine {
        let mut own = vec![None; STATS.len()];
        if self.own.len() == STATS.len() { for (was, is) in Self::LASTING { own[is] = Some(self.own[was].min(FORMER_MAX) * (MAX_LEVEL / FORMER_MAX)); } }
        Nine { mode: self.mode.clone(), own, fixed: Self::LASTING.iter().filter(|(was, _)| self.fixed.contains(was)).map(|x| x.1).collect() }
    }
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Line { pub label: String, pub text: String }

/// One game of one driver on one platform. Nothing in here is ever needed by another game.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct GameProfile {
    /// Its name inside this file. A game played on two platforms is there twice.
    pub key: String,
    /// Id in the game list; empty for a game the person added.
    pub game: String,
    /// Only for games that are not in the list.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub name: String,
    pub platform: String,
    pub favourite: bool,
    /// The same game a second time counts of its own, because it is another career and not a copy of the first.
    #[serde(skip_serializing_if = "is_false")]
    pub separate: bool,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub note: String,
    pub entries: Vec<Entry>,
    #[serde(flatten)]
    pub more: More,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Group { #[default] Statistic, Record, Achievement, Vehicle }
impl Group {
    /// A car or an achievement says enough with its name; a value beside it is only a detail.
    pub fn speaks(self) -> bool { matches!(self, Group::Achievement | Group::Vehicle) }
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Entry {
    /// The id from the game list, or a name of its own starting with "own-".
    pub key: String,
    pub group: Group,
    /// Only for entries that are not in the game list, together with `kind`.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub label: String,
    #[serde(skip_serializing_if = "is_text")]
    pub kind: Kind,
    /// Kept, but left out of the portfolio and the cards.
    #[serde(skip_serializing_if = "is_false")]
    pub hidden: bool,
    /// The person decided that this is something of its own, although its name sounds like a statistic of the list.
    #[serde(skip_serializing_if = "is_false")]
    pub apart: bool,
    /// What counts. Missing means: nothing was entered or imported yet.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub now: Option<Reading>,
    /// Earlier values, and those other sources gave. Nothing is thrown away when values disagree.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub others: Vec<Reading>,
    #[serde(flatten)]
    pub more: More,
}

fn is_false(b: &bool) -> bool { !b }
fn is_text(k: &Kind) -> bool { *k == Kind::Text }

/// One value as one source gave it.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Reading {
    /// Nothing here means: the source was asked and had no value. That is not zero.
    pub value: Option<Value>,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub unit: String,
    pub source: Source,
    /// The day it was entered or imported, as 2026-12-29.
    pub date: String,
    /// Typed, corrected or confirmed by the person, or taken from the game or an official service directly.
    pub checked: bool,
    /// The picture or file it was read from.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub file: String,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub note: String,
    /// The name and the value exactly as they stood there.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub said: String,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub seen: String,
    /// How certain it was read, from 1 to 100; 0 when nobody knows.
    #[serde(skip_serializing_if = "is_zero")]
    pub sure: u8,
    /// What had been read before the person corrected it.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub was: String,
    /// Where in the picture, as shares of its width and height.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub spot: Option<[f32; 4]>,
    /// The picture's or file's fingerprint: the same one is recognised under any name and never counts twice.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub print: String,
    /// When the picture was taken or the file written, as 2026-12-30 00:11.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub taken: String,
    /// How much a share or an average was worked out from: races, laps or chances, as the statistic says. Kept beside the value,
    /// so that the nine driver statistics know what it is worth.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub sample: Option<f64>,
    /// The person looked at it and decided for another value.
    #[serde(skip_serializing_if = "is_false")]
    pub declined: bool,
    #[serde(flatten)]
    pub more: More,
}
fn is_zero(n: &u8) -> bool { *n == 0 }

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Origin {
    #[default]
    Typed,
    /// Read from a picture on this PC.
    Picture,
    /// Read from a picture by an AI service.
    Ai,
    /// A file the game itself wrote.
    Game,
    /// A table or export the person chose.
    File,
    /// An online service, named in `Source::name`.
    Service,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Source { pub kind: Origin, #[serde(skip_serializing_if = "String::is_empty")] pub name: String }

/// Which game statistics stand on the cards in place of the nine driver statistics.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Card { pub info: Side, pub trading: Side }

/// The choice for one card. Each card has its own, because they are for different eyes.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Side { pub on: bool, pub picks: Vec<Pick> }

/// In place of a game's key: the statistic of all games together.
pub const ALL: &str = "all";

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Pick { pub game: String, pub entry: String }

fn cut(s: &mut String, max: usize) {
    let t: String = s.split(|c: char| c.is_control()).collect::<Vec<_>>().join(" ").trim().chars().take(max).collect();
    if *s != t { *s = t; }
}

fn tidy_lines(v: &mut Vec<String>) { for s in v.iter_mut() { cut(s, LIMITS.line); } v.retain(|s| !s.is_empty()); v.truncate(LIMITS.lines); }

impl Racer {
    /// Reads the file beside a profile. The error says what is wrong in words.
    pub fn from_text(text: &str) -> Result<Self, String> {
        let r: Racer = serde_json::from_str(text.trim_start_matches('\u{feff}')).map_err(|_| "it is damaged or no StatRacers file".to_string())?;
        match r.version {
            0 => Err("it is no StatRacers file".into()),
            1..=FORMAT => Ok(r.tidy()),
            _ => Err("it was made by a newer version of StatRacers".into()),
        }
    }

    /// The file also names every game and statistic in words, so that a version which does not know one can still show and keep it.
    pub fn to_text(&self) -> String {
        let long = self.games.len() > OLD_GAMES || self.games.iter().any(|g| g.entries.len() > OLD_ENTRIES || g.entries.iter().any(|e| e.others.len() > OLD_OTHERS));
        let mut r = Racer { version: if long { FORMAT } else { 1 }, ..self.clone() };
        for g in &mut r.games {
            let Some(rules) = g.rules() else { continue };
            if !g.game.is_empty() { g.name = rules.name.clone(); }
            for e in &mut g.entries { if let Some(s) = rules.any(&e.key) { e.label = s.name.clone(); e.kind = s.kind; } }
        }
        serde_json::to_string_pretty(&r).unwrap_or_default() + "\n"
    }

    /// Nothing worth a file of its own.
    pub fn is_empty(&self) -> bool { Racer { version: 0, ..self.clone() } == Racer::default() }

    pub fn game(&self, key: &str) -> Option<&GameProfile> { self.games.iter().find(|g| g.key == key) }
    pub fn game_mut(&mut self, key: &str) -> Option<&mut GameProfile> { self.games.iter_mut().find(|g| g.key == key) }

    /// Puts everything into the allowed form. Applied to all data that arrives from the interface or from a file.
    pub fn tidy(mut self) -> Self {
        self.version = 0;
        cut(&mut self.alias, LIMITS.alias);
        for p in &mut self.platforms { cut(p, 20); }
        self.platforms.retain(|p| !p.is_empty());
        self.platforms.truncate(PLATFORMS.len() * 2);
        for d in &mut self.disciplines { cut(d, LIMITS.label); }
        self.disciplines.retain(|d| !d.is_empty());
        self.disciplines.truncate(DISCIPLINES.len());
        tidy_lines(&mut self.accomplishments);
        for l in &mut self.custom { cut(&mut l.label, LIMITS.label); cut(&mut l.text, LIMITS.line); }
        self.custom.retain(|l| !l.label.is_empty() || !l.text.is_empty());
        self.custom.truncate(LIMITS.lines);
        self.games.truncate(LIMITS.games);
        let mut seen = Vec::new();
        self.games.retain_mut(|g| {
            g.tidy();
            // two games under one key can only come from a file put together by hand; neither is lost
            if seen.contains(&g.key) { g.key = (2..).map(|n| format!("{}-{n}", g.key)).find(|k| !seen.contains(k)).unwrap_or_default(); }
            let fine = !g.key.is_empty() && g.key != ALL && (g.is_listed() || !g.name.is_empty());
            if fine { seen.push(g.key.clone()); }
            fine
        });
        let mut card = std::mem::take(&mut self.card);
        for side in [&mut card.info, &mut card.trading] {
            let mut picked: Vec<Pick> = Vec::new();
            for p in std::mem::take(&mut side.picks) {
                let there = if p.game == ALL { registry().common(&p.entry).is_some() } else { self.game(&p.game).is_some_and(|g| g.entry(&p.entry).is_some()) };
                if !picked.contains(&p) && there { picked.push(p); }
            }
            picked.truncate(LIMITS.picks);
            side.picks = picked;
        }
        self.card = card;
        if !["games", "hand"].contains(&self.levels.mode.as_str()) || self.levels.own.len() > STATS.len() || self.levels.fixed.len() > STATS.len() { self.levels = Former::default(); }
        if self.nine.is_untouched() && !self.levels.is_untouched() { self.nine = self.levels.now(); }
        if !["games", "hand"].contains(&self.nine.mode.as_str()) { self.nine = Nine::default(); }
        if self.nine.own.len() != STATS.len() { self.nine.own.clear(); }
        for v in &mut self.nine.own { *v = v.map(|v| v.min(MAX_LEVEL)); }
        self.nine.fixed.retain(|i| *i < STATS.len());
        self.nine.fixed.sort_unstable();
        self.nine.fixed.dedup();
        self
    }
}

/// The names of all statistics of a game. They are prepared once and kept, because that takes longer than everything else
/// that is done with them.
fn names_of(game: &'static Game) -> &'static Names<'static> {
    static KEPT: Mutex<BTreeMap<String, &'static Names<'static>>> = Mutex::new(BTreeMap::new());
    static NOTHING: Learned = Learned::new();
    KEPT.lock().unwrap_or_else(PoisonError::into_inner).entry(game.id.clone()).or_insert_with(|| Box::leak(Box::new(Names::new(game.all().cloned().collect::<Vec<_>>().leak(), &NOTHING))))
}

/// The statistic of the list that a name of the person's own means, if it means one. Asked for all games after every change, so
/// the answer is kept.
fn meaning(game: &'static Game, label: &str) -> Option<&'static Stat> {
    static KEPT: Mutex<BTreeMap<String, BTreeMap<String, Option<&'static Stat>>>> = Mutex::new(BTreeMap::new());
    let mut kept = KEPT.lock().unwrap_or_else(PoisonError::into_inner);
    let of = if let Some(m) = kept.get_mut(&game.id) { m } else { kept.entry(game.id.clone()).or_default() };
    if let Some(s) = of.get(label) { return *s; }
    if of.len() > 2 * LIMITS.entries { of.clear(); }
    let names = names_of(game);
    let s = names.of(label, true).filter(|m| !m.career && !m.single).and_then(|m| game.any(&names.stats[m.stat].id));
    of.insert(label.into(), s);
    s
}

impl GameProfile {
    /// What this game can have. Nothing for a game only a newer version knows; it keeps its name.
    pub fn rules(&self) -> Option<&'static Game> { registry().rules(&self.game) }
    fn is_listed(&self) -> bool { registry().game(&self.game).is_some() }
    pub fn title(&self) -> &str { registry().game(&self.game).map_or(&self.name, |g| &g.name) }
    pub fn entry(&self, key: &str) -> Option<&Entry> { self.entries.iter().find(|e| e.key == key) }
    pub fn entry_mut(&mut self, key: &str) -> Option<&mut Entry> { self.entries.iter_mut().find(|e| e.key == key) }
    /// The statistic behind an entry; nothing for one of the person's own.
    pub fn stat(&self, key: &str) -> Option<&'static Stat> { self.rules().and_then(|g| g.any(key)) }

    fn tidy(&mut self) {
        cut(&mut self.key, 80);
        cut(&mut self.name, LIMITS.label);
        cut(&mut self.note, LIMITS.note);
        cut(&mut self.platform, 20);
        let rules = self.rules();
        if self.is_listed() { self.name.clear(); }
        let mut seen = Vec::new();
        self.entries.retain_mut(|e| {
            e.tidy(rules.and_then(|g| g.any(&e.key)));
            // an entry nobody can name any more would only be a riddle
            let fine = !e.key.is_empty() && !seen.contains(&e.key) && (rules.is_some_and(|g| g.any(&e.key).is_some()) || !e.label.is_empty());
            if fine { seen.push(e.key.clone()); }
            fine
        });
        self.entries.truncate(LIMITS.entries);
    }

    /// Entries of the person's own that mean a statistic of the list, such as "Number of 1st place finishes" from an earlier
    /// version: the place of each entry, and the statistic.
    pub fn other_names(&self) -> Vec<(usize, &'static Stat)> {
        let numbers = |k: Kind| matches!(k, Kind::Count | Kind::Number | Kind::Level);
        let Some(rules) = self.rules().filter(|_| self.entries.iter().any(|e| e.group == Group::Statistic && !e.label.is_empty())) else { return vec![] };
        self.entries.iter().enumerate().filter(|(_, e)| e.group == Group::Statistic && !e.label.is_empty() && !e.apart).filter_map(|(i, e)| {
            let s = meaning(rules, &e.label)?;
            (self.entry(&s.id).is_none() && (e.kind == s.kind || (numbers(e.kind) && numbers(s.kind)))).then_some((i, s))
        }).collect()
    }
    /// Whether the rules would take this name for a statistic of the list.
    pub fn sounds_known(&self, label: &str) -> bool { self.rules().is_some_and(|g| names_of(g).of(label, true).is_some()) }
    pub fn under_another_name(&self, stat: &Stat) -> Option<usize> { self.other_names().into_iter().find(|(_, s)| s.id == stat.id).map(|(i, _)| i) }

    /// A key no entry of this game has yet.
    pub fn free_key(&self) -> String { (1..).map(|n| format!("own-{n}")).find(|k| self.entry(k).is_none()).unwrap_or_default() }
}

impl Entry {
    fn tidy(&mut self, rule: Option<&Stat>) {
        cut(&mut self.key, 40);
        cut(&mut self.label, LIMITS.stat);
        if rule.is_some() { self.label.clear(); self.kind = Kind::Text; self.group = Group::Statistic; }
        let kind = rule.map_or(self.kind, |r| r.kind);
        for r in self.now.iter_mut().chain(&mut self.others) { r.tidy(kind); }
        // what the person decided about is the last to go
        while self.others.len() > LIMITS.others { let at = self.others.iter().rposition(|r| !r.declined).unwrap_or(self.others.len() - 1); self.others.remove(at); }
    }
    pub fn kind(&self, rule: Option<&Stat>) -> Kind { rule.map_or(self.kind, |r| r.kind) }
}

impl Reading {
    fn tidy(&mut self, kind: Kind) {
        cut(&mut self.unit, 10);
        cut(&mut self.source.name, LIMITS.line);
        cut(&mut self.note, LIMITS.note);
        cut(&mut self.said, 80);
        cut(&mut self.seen, 60);
        cut(&mut self.was, 60);
        cut(&mut self.print, 40);
        self.sure = self.sure.min(100);
        self.sample = self.sample.filter(|n| n.is_finite() && *n >= 0.0);
        if !is_day(&self.date) { self.date.clear(); }
        if !self.taken.is_empty() && !(self.taken.len() == 16 && self.taken.is_ascii() && is_day(&self.taken[..10]) && self.taken[..10] <= *"2100") { self.taken.clear(); }
        if self.spot.is_some_and(|s| s.iter().any(|v| !v.is_finite() || !(0.0..=1.0).contains(v)) || s[0] >= s[2] || s[1] >= s[3]) { self.spot = None; }
        let words = matches!(kind, Kind::Text | Kind::Grade);
        match &mut self.value {
            Some(Value::Text(t)) => cut(t, LIMITS.text),
            Some(Value::Number(n)) if words => self.value = Some(Value::Text(n.to_string())),
            _ => {}
        }
        // words where a number belongs, or a number that is none, are no value
        let bad = match &self.value { Some(Value::Text(t)) => !words || t.is_empty(), Some(Value::Number(n)) => !n.is_finite() || n.abs() > MOST, None => false };
        if bad { self.value = None; }
    }

    /// The same value from the same place, so that repeating an import changes nothing. Two pictures are two places.
    pub fn same_as(&self, other: &Reading) -> bool {
        let pictures = [self, other].iter().all(|r| matches!(r.source.kind, Origin::Picture | Origin::Ai) && !(r.print.is_empty() && r.file.is_empty()));
        self.source == other.source && self.same_value(other) && (!pictures || self.same_file(other))
    }
    pub fn same_value(&self, other: &Reading) -> bool {
        match (&self.value, &other.value) {
            // 1 km and 1000 m are the same; so are 14357.7 mi and 23106.5 km, as far as games round them
            (Some(Value::Number(a)), Some(Value::Number(b))) if self.unit != other.unit && !self.unit.is_empty() && !other.unit.is_empty() => convert(*a, &self.unit, &other.unit).is_some_and(|a| (a - b).abs() <= 0.06_f64.max(b.abs() * 1e-5)),
            (Some(a), Some(b)) => a.same(b),
            (None, None) => true,
            _ => false,
        }
    }
    /// From the same picture or file, whatever it is called now.
    pub fn same_file(&self, other: &Reading) -> bool { if self.print.is_empty() || other.print.is_empty() { matches!(self.source.kind, Origin::Picture | Origin::Ai) && !self.file.is_empty() && self.file == other.file && self.source.kind == other.source.kind } else { self.print == other.print } }
    /// When it was true: the picture's own time, else the day it was imported.
    pub fn when(&self) -> &str { if self.taken.is_empty() { &self.date } else { &self.taken } }
    /// How the program came to the value, for showing it.
    pub fn state(&self) -> &'static str {
        match self.source.kind {
            Origin::Typed => "typed",
            _ if self.value.is_none() => "missing",
            _ if !self.was.is_empty() => "corrected",
            Origin::Game | Origin::Service => "direct",
            _ if self.checked => "confirmed",
            _ => "detected",
        }
    }
    /// Read, but so unclear that nobody should rely on it before a person has looked.
    pub fn is_doubtful(&self) -> bool { (1..SURE).contains(&self.sure) && !self.checked && self.was.is_empty() }
}

/// A day that exists, as 2026-12-29.
fn is_day(d: &str) -> bool {
    let n = |r: std::ops::Range<usize>| d.get(r).and_then(|t| t.parse::<u32>().ok()).unwrap_or(0);
    d.len() == 10 && d.bytes().enumerate().all(|(i, b)| if i == 4 || i == 7 { b == b'-' } else { b.is_ascii_digit() }) && (1..=12).contains(&n(5..7)) && (1..=31).contains(&n(8..10)) && n(0..4) >= 1980
}

/// Today, as the PC's own calendar says.
pub fn today() -> String { crate::storage::clock::day(std::time::SystemTime::now()) }

#[cfg(test)]
mod tests {
    use super::*;

    fn reading(value: Value) -> Reading { Reading { value: Some(value), date: "2026-12-29".into(), checked: true, ..Reading::default() } }

    fn full() -> Racer {
        Racer {
            alias: "Ekouh".into(), platforms: vec!["PC".into(), "PlayStation".into()], disciplines: vec!["Drifting".into()], accomplishments: vec!["First podium at Spa".into()],
            custom: vec![Line { label: "Wheel".into(), text: "MOZA R9".into() }],
            games: vec![
                GameProfile { key: "nfs-heat".into(), game: "nfs-heat".into(), platform: "PlayStation".into(), favourite: true, entries: vec![
                    Entry { key: "wins".into(), now: Some(reading(Value::Number(0.0))), ..Entry::default() },
                    Entry { key: "races".into(), now: Some(Reading { date: "2026-12-29".into(), ..Reading::default() }), ..Entry::default() },
                    Entry { key: "own-1".into(), label: "Longest drift".into(), kind: Kind::Distance, group: Group::Record, now: Some(Reading { unit: "m".into(), ..reading(Value::Number(412.5)) }), ..Entry::default() },
                ], ..GameProfile::default() },
                GameProfile { key: "own-game".into(), name: "Kart League 3000".into(), entries: vec![Entry { key: "wins".into(), now: Some(reading(Value::Number(4.0))), ..Entry::default() }], ..GameProfile::default() },
            ],
            card: Card { info: Side { on: true, picks: vec![Pick { game: "nfs-heat".into(), entry: "wins".into() }] }, ..Card::default() },
            ..Racer::default()
        }
    }

    #[test]
    fn everything_survives_saving_and_opening() {
        let r = full().tidy();
        assert_eq!(Racer::from_text(&r.to_text()).unwrap(), r);
        // zero, "the source had nothing" and "never imported" are three different things in the file
        let g = &r.games[0];
        assert_eq!(g.entry("wins").unwrap().now.as_ref().unwrap().value, Some(Value::Number(0.0)));
        assert_eq!(g.entry("races").unwrap().now.as_ref().unwrap().value, None);
        assert!(g.entry("distance").is_none());
    }

    #[test]
    fn what_a_newer_version_adds_is_kept_and_a_newer_format_is_left_alone() {
        let text = full().to_text().replacen("\"alias\"", "\"mood\": {\"now\": 3},\n  \"alias\"", 1);
        assert!(Racer::from_text(&text).unwrap().to_text().contains("\"mood\""));
        // a game, a statistic, a platform and lines this version does not know: shown under their names, and still there after saving
        let text = full().to_text().replace("nfs-heat", "nfs-storm").replace("Need for Speed Heat", "Need for Speed Storm").replace("PlayStation", "Dreambox").replacen("\"checked\": true", "\"checked\": true,\n            \"goal\": 5", 1);
        let r = Racer::from_text(&text).unwrap();
        assert_eq!((r.games.len(), r.games[0].title(), r.games[0].platform.as_str(), r.games[0].entry("wins").unwrap().label.as_str()), (2, "Need for Speed Storm", "Dreambox", "Wins"));
        assert_eq!(r.to_text(), text);
        let text = full().to_text().replace("\"races\"", "\"kart-rating\"").replace("\"label\": \"Races\"", "\"label\": \"Kart Rating\"");
        let r = Racer::from_text(&text).unwrap();
        assert_eq!((r.games[0].entry("kart-rating").unwrap().label.as_str(), r.to_text()), ("Kart Rating", text));
        assert!(Racer::from_text(&full().to_text().replacen("\"version\": 1", "\"version\": 7", 1)).unwrap_err().contains("newer version"));
        for bad in ["", "{}", "[]", "{\"version\": 1, \"games\": 4}", "Driver Name=A"] { assert!(Racer::from_text(bad).is_err(), "{bad}"); }
    }

    #[test]
    fn damaged_entries_do_not_spoil_the_rest() {
        let mut r = full();
        r.games[0].entries[0].now = Some(reading(Value::Text("many".into())));
        r.games[0].entries.push(Entry { key: "unknown-thing".into(), now: Some(reading(Value::Number(1.0))), ..Entry::default() });
        r.games.push(r.games[0].clone());
        r.games.push(GameProfile { key: "x".into(), game: "a game nobody knows".into(), ..GameProfile::default() });
        r.alias = "A\nB".repeat(40);
        r.card.info.picks.push(Pick { game: "gone".into(), entry: "wins".into() });
        let r = r.tidy();
        assert_eq!((r.games.len(), r.games[0].entries.len(), r.card.info.picks.len(), r.alias.chars().count()), (3, 3, 1, LIMITS.alias));
        // the same game twice in a file: both are kept, and can be told apart
        assert_eq!((r.games[2].key.clone(), r.games[2].entries.len()), (format!("{}-2", r.games[0].key), r.games[0].entries.len()));
        assert_eq!(r.games[0].entries[0].now.as_ref().unwrap().value, None);
    }

    /// The first 2.2.0 would cut a longer file off without a word, so it gets one that it refuses to open.
    #[test]
    fn a_file_that_is_too_long_for_older_versions_says_so() {
        let of = |entries: usize, others: usize| {
            let entry = |i: usize| Entry { key: format!("own-{i}"), label: format!("Thing {i}"), kind: Kind::Count, now: Some(Reading { value: Some(Value::Number(1.0)), ..Reading::default() }), others: (0..others).map(|n| Reading { value: Some(Value::Number(n as f64 + 2.0)), ..Reading::default() }).collect(), ..Entry::default() };
            Racer { games: vec![GameProfile { key: "acc".into(), game: "assetto-corsa-competizione".into(), entries: (0..entries).map(entry).collect(), ..GameProfile::default() }], ..Racer::default() }.to_text()
        };
        assert!([of(200, 12), of(1, 0)].iter().all(|t| t.contains("\"version\": 1")) && [of(201, 0), of(1, 13)].iter().all(|t| t.contains("\"version\": 2")));
    }

    #[test]
    fn an_empty_driver_needs_no_file() { assert!(Racer::default().is_empty() && !full().is_empty()); }
}
