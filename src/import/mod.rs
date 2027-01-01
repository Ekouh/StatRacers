//! Getting values into a game profile. Every source (pictures, game files, tables, online services) only delivers findings.
//! What happens then is the same for all: the findings are compared with what is there, the person reviews them, and only
//! what they accept is taken over. No source can write into a profile by itself.
pub mod evidence;
pub mod labels;
pub mod laps;
pub mod learned;
pub mod picture;
pub mod races;
pub mod readers;
pub mod table;

use crate::model::{games::{Game, Growth, Stat}, normal::{self, Learned, Lesson, Names}, racer::{Entry, GameProfile, Group, Racer, Reading, Source, LIMITS}, settle::{doubts, judge, leaps}, value::{convert, parse, plain, Kind, Value}};
pub use crate::model::settle::State;
use serde::{Deserialize, Serialize};

/// One value a source came up with.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Finding {
    /// The statistic in the game list, if it is one.
    pub stat: Option<String>,
    pub group: Group,
    pub label: String,
    /// The name exactly as it stood there.
    pub said: String,
    pub kind: Kind,
    /// Nothing: the source was asked and has no value.
    pub value: Option<Value>,
    pub unit: String,
    /// The text as it stood in the picture or file.
    pub seen: String,
    /// How certain the reading is, from 0 to 100.
    pub sure: u8,
    pub note: String,
    /// Which of the files it comes from.
    pub from: usize,
    /// Number of the picture, and where in it, as shares of its width and height.
    pub spot: Option<(usize, [f32; 4])>,
    /// It stood under a heading such as ONLINE, so its name alone does not say what it is.
    pub part: bool,
    /// See `Reading::sample`.
    pub sample: Option<f64>,
}

/// Everything one source delivered in one go.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Haul {
    pub source: Source,
    pub findings: Vec<Finding>,
    /// What the person should know about them.
    pub notes: Vec<String>,
    /// Straight from the game or an official service, so nobody has to compare it.
    pub checked: bool,
    /// The files it came from, in the order of `Finding::spot`.
    pub files: Vec<String>,
    /// Their fingerprints, and when they were taken or written; in the same order.
    pub prints: Vec<String>,
    pub taken: Vec<String>,
}

pub use crate::model::racer::SURE;

/// A value another picture or place of the same import gave for the same statistic.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Rival { /** Nothing to decide: it says the same, or is only an older picture of a value that has grown. */ pub quiet: bool, pub value: Option<Value>, pub unit: String, pub said: String, pub seen: String, pub sure: u8, pub spot: Option<(usize, [f32; 4])>, pub file: String, pub print: String, pub taken: String, pub sample: Option<f64> }

/// One line of the review.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Row {
    /// The entry it belongs to; empty for a new one of the person's own.
    pub key: String,
    /// The statistic StatRacers took it for. The person can choose another one, and that is remembered.
    pub first: String,
    pub group: Group,
    pub label: String,
    pub said: String,
    pub kind: Kind,
    pub words: Vec<String>,
    /// See `Finding::part`. What the person says about it is no lesson for the same name elsewhere.
    pub part: bool,
    pub value: Option<Value>,
    pub unit: String,
    pub seen: String,
    /// What had been read, when the person corrected it.
    pub was: String,
    pub sure: u8,
    pub note: String,
    pub state: State,
    pub now: Option<Reading>,
    /// Other values for the same statistic in this import.
    pub also: Vec<Rival>,
    pub spot: Option<(usize, [f32; 4])>,
    pub file: String,
    pub print: String,
    pub taken: String,
    pub sample: Option<f64>,
    // ---- what the person decided
    /// Take this value over.
    #[serde(rename = "use")]
    pub take: bool,
    /// Looked at and right.
    pub checked: bool,
}

impl Row {
    fn reading(&self, source: &Source, day: &str) -> Reading {
        // corrected by hand: what was read is still worth knowing
        Reading { value: self.value.clone(), unit: self.unit.clone(), source: source.clone(), date: day.into(), checked: self.checked, file: self.file.clone(), note: self.note.clone(), said: self.said.clone(), seen: self.seen.clone(), sure: self.sure, was: self.was.clone(), spot: self.spot.map(|s| s.1), print: self.print.clone(), taken: self.taken.clone(), sample: self.sample.filter(|_| self.was.is_empty()), ..Reading::default() }
    }
    fn rival(&self) -> Rival { Rival { quiet: false, value: self.value.clone(), unit: self.unit.clone(), said: self.said.clone(), seen: self.seen.clone(), sure: self.sure, spot: self.spot, file: self.file.clone(), print: self.print.clone(), taken: self.taken.clone(), sample: self.sample } }
    fn put(&mut self, r: Rival) { (self.value, self.unit, self.said, self.seen, self.sure, self.spot, self.file, self.print, self.taken, self.sample) = (r.value, r.unit, r.said, r.seen, r.sure, r.spot, r.file, r.print, r.taken, r.sample); }
}

impl Rival {
    fn reading(&self, source: &Source, day: &str) -> Reading { Reading { value: self.value.clone(), unit: self.unit.clone(), source: source.clone(), date: day.into(), file: self.file.clone(), said: self.said.clone(), seen: self.seen.clone(), sure: self.sure, spot: self.spot.map(|s| s.1), print: self.print.clone(), taken: self.taken.clone(), sample: self.sample, ..Reading::default() } }
}

/// How a statistic of this game behaves over time; one of the person's own by its kind.
fn growth(g: &GameProfile, key: &str, kind: Kind) -> Growth { g.stat(key).map_or_else(|| crate::model::games::growth(kind, None), Stat::growth) }

/// Compares findings with what the profile already has. The second list says what the person should know.
pub fn review(racer: &Racer, game: &str, haul: &Haul) -> (Vec<Row>, Vec<String>) {
    let Some(profile) = racer.game(game) else { return (vec![], vec![]) };
    let rules = profile.rules();
    let (mut rows, mut notes): (Vec<Row>, Vec<String>) = (Vec::new(), Vec::new());
    let named = |n: usize| haul.files.get(n).map(|f| f.rsplit(['/', '\\']).next().unwrap_or(f).to_string()).unwrap_or_default();
    // the same picture under two names is one picture
    let twice: Vec<Option<usize>> = haul.prints.iter().enumerate().map(|(i, p)| haul.prints[..i].iter().position(|o| o == p && !p.is_empty())).collect();
    for (i, first) in twice.iter().enumerate().filter_map(|(i, f)| f.map(|f| (i, f))) { notes.push(if named(i) == named(first) { format!("{} was chosen twice and counts once.", named(i)) } else { format!("{} is the same picture as {} and counts once.", named(i), named(first)) }); }
    for (i, p) in haul.prints.iter().enumerate().filter(|(i, p)| !p.is_empty() && twice[*i].is_none()) {
        if let Some(o) = racer.games.iter().find(|g| g.key != game && g.entries.iter().flat_map(Entry::readings).any(|r| r.print == *p)) { notes.push(format!("{} was already imported into {}. If it belongs there, do not take it over here: it would count twice.", named(i), o.title())); }
    }
    for f in &haul.findings {
        let n = f.from;
        if twice.get(n).copied().flatten().is_some() { continue; }
        let stat = f.stat.as_ref().and_then(|s| rules?.any(s));
        let there = match stat {
            Some(s) => profile.entry(&s.id).or_else(|| profile.under_another_name(s).map(|i| &profile.entries[i])),
            None => profile.entries.iter().find(|e| !e.label.is_empty() && e.group == f.group && plain(&e.label) == plain(&f.label)),
        };
        let kind = stat.map_or(f.kind, |s| s.kind);
        let mut row = Row {
            key: stat.map(|s| s.id.clone()).or_else(|| there.map(|e| e.key.clone())).unwrap_or_default(), first: stat.map(|s| s.id.clone()).unwrap_or_default(), group: f.group, label: stat.map_or(&f.label, |s| &s.name).clone(), said: f.said.clone(), kind, words: stat.map(|s| s.words.clone()).unwrap_or_default(),
            value: f.value.clone(), unit: f.unit.clone(), seen: f.seen.clone(), sure: f.sure, note: f.note.clone(), now: there.and_then(|e| e.now.clone()), spot: f.spot, part: f.part, sample: f.sample,
            file: haul.files.get(n).cloned().unwrap_or_default(), print: haul.prints.get(n).cloned().unwrap_or_default(), taken: haul.taken.get(n).cloned().unwrap_or_default(), checked: haul.checked && f.sure >= SURE, ..Row::default()
        };
        let grows = growth(profile, &row.key, kind);
        // the same statistic twice in one import, or two lines of the same name
        let named = |r: &Row| row.key.is_empty() && r.key.is_empty() && r.group == row.group && !row.label.trim().is_empty() && plain(&r.label) == plain(&row.label);
        if let Some(first) = rows.iter_mut().find(|r| (!row.key.is_empty() && r.key == row.key) || named(r)) {
            let (a, b) = (first.reading(&haul.source, ""), row.reading(&haul.source, ""));
            if a.same_value(&b) || (a.value.is_none() && b.value.is_none()) {
                // two witnesses; the clearer one is shown
                if row.sure > first.sure { let old = first.rival(); first.put(row.rival()); if a.print != b.print { first.also.push(Rival { quiet: true, ..old }); } } else if a.print != b.print { first.also.push(Rival { quiet: true, ..row.rival() }); }
                continue;
            }
            // two pictures from different days, and the later one has grown: that is no contradiction
            let later = match (a.taken.is_empty() || b.taken.is_empty() || a.print == b.print, a.taken.cmp(&b.taken)) { (false, std::cmp::Ordering::Less) => Some((&a, &b)), (false, std::cmp::Ordering::Greater) => Some((&b, &a)), _ => None };
            let clear = first.sure >= SURE && row.sure >= SURE && later.is_some_and(|(old, new)| if grows == Growth::Latest { true } else { crate::model::settle::beats(grows, new, old) || grows == Growth::Down });
            let swap = if clear { crate::model::settle::beats(grows, &b, &a) } else { row.sure > first.sure };
            let other = if swap { let old = first.rival(); first.put(row.rival()); old } else { row.rival() };
            if !clear {
                first.note = format!("Another place says {}.", if other.seen.is_empty() { "something else" } else { &other.seen });
                first.sure = first.sure.min(SURE - 1);
            }
            first.also.push(Rival { quiet: clear, ..other });
            continue;
        }
        if stat.is_some() && there.is_some_and(|e| !e.label.is_empty() && profile.entry(&row.key).is_none()) { row.note = join(&row.note, &format!("Until now this was kept as \"{}\".", there.map_or("", |e| &e.label))); }
        rows.push(row);
    }
    for row in &mut rows {
        let there = profile.entry(&row.key).or_else(|| profile.stat(&row.key).and_then(|s| profile.under_another_name(s)).map(|i| &profile.entries[i]));
        let new = row.reading(&haul.source, "");
        let grows = growth(profile, &row.key, row.kind);
        let (state, why) = judge(grows, there, &new);
        row.state = if row.group.speaks() && there.is_some_and(|e| e.now.as_ref().is_some_and(|n| n.value.is_none())) && new.value.is_none() { State::Same } else { state };
        row.note = join(&row.note, why);
        if state == State::Update && row.now.as_ref().is_some_and(|now| leaps(grows, now, &new)) { row.sure = row.sure.min(60); row.note = join(&row.note, "Several times as much as before. Please compare."); }
        // what is there stays until the person says otherwise; so do values that could not be read clearly
        row.take = (row.value.is_some() || row.group.speaks()) && row.sure >= SURE && matches!(row.state, State::New | State::Update);
    }
    for d in doubts(&|id| { let r = rows.iter().find(|r| r.take && means(profile, &r.key, id)); r.map_or_else(|| profile.entries.iter().find(|e| means(profile, &e.key, id)).and_then(|e| standard(e.now.as_ref()?.value.as_ref()?, &e.now.as_ref()?.unit, id)), |r| standard(r.value.as_ref()?, &r.unit, id)) }) {
        for row in rows.iter_mut().filter(|r| r.take && d.about.iter().any(|id| means(profile, &r.key, id))) { row.take = false; row.sure = row.sure.min(60); row.note = join(&row.note, &d.text); }
    }
    // values for the game's own statistics first, then what was worked out, then the rest; each in the order they were found
    rows.sort_by_key(|r| (r.group != Group::Statistic, !rules.is_some_and(|g| g.any(&r.key).is_some()), rules.and_then(|g| g.any(&r.key)).is_some_and(|s| s.made)));
    (rows, notes)
}

fn join(a: &str, b: &str) -> String { if a.is_empty() || b.is_empty() || a.contains(b) { format!("{a}{}", if a.contains(b) { "" } else { b }) } else { format!("{a} {b}") } }
/// Whether an entry is this common statistic in its game.
fn means(g: &GameProfile, key: &str, common: &str) -> bool { g.stat(key).is_some_and(|s| s.common.as_deref() == Some(common)) }
/// A value in the unit the common statistic is counted in.
fn standard(v: &Value, unit: &str, common: &str) -> Option<f64> { convert(v.number()?, unit, &crate::model::games::registry().common(common)?.unit) }

/// Puts the accepted rows into the game profile. Everything else is kept in the history: older values, those the person turned
/// down, and second witnesses of the same value. So each value can be traced, and taking a source away brings back what was there before.
pub fn take(racer: &mut Racer, game: &str, source: &Source, rows: &[Row], day: &str) -> Result<Taken, String> {
    let g = racer.game_mut(game).ok_or("This game is not in the profile any more.")?;
    let (mut taken, mut moved, mut full, mut written) = (0, Vec::new(), 0, Vec::new());
    for r in rows {
        let new = r.reading(source, day);
        let stat = g.stat(&r.key);
        let at = g.entries.iter().position(|e| !r.key.is_empty() && e.key == r.key).or_else(|| match stat { Some(s) => g.under_another_name(s), None => (!r.label.trim().is_empty()).then(|| g.entries.iter().position(|e| e.group == r.group && plain(&e.label) == plain(&r.label) && !e.label.is_empty())).flatten() });
        let at = match at {
            Some(at) => at,
            // the game's own statistic was there, but without a value: that is worth knowing, and is not zero
            None if !r.take && !(stat.is_some() && r.value.is_none()) => continue,
            None => {
                if stat.is_none() && r.label.trim().is_empty() { return Err("One of the values has no name yet.".into()); }
                if g.entries.len() >= LIMITS.entries { full += 1; continue; }
                let key = if stat.is_some() { r.key.clone() } else { g.free_key() };
                let apart = stat.is_none() && r.group == Group::Statistic && (!r.first.is_empty() || g.sounds_known(&r.label));
                g.entries.push(Entry { key, apart, group: r.group, label: if stat.is_some() { String::new() } else { r.label.clone() }, kind: if stat.is_some() { Kind::Text } else { r.kind }, ..Entry::default() });
                g.entries.len() - 1
            }
        };
        let kind = stat.map_or(r.kind, |s| s.kind);
        let grows = growth(g, &r.key, kind);
        let e = &mut g.entries[at];
        // what an earlier version kept under the name in the picture is the statistic it means from now on
        if let Some(s) = stat.filter(|s| r.take && e.key != s.id) { moved.push((e.key.clone(), s.id.clone())); (e.key, e.label, e.kind) = (s.id.clone(), String::new(), Kind::Text); }
        match r.state {
            _ if r.take => {
                // two lines of one table for the same entry are two values, and not one read twice
                let was = e.now.clone().filter(|w| written.contains(&at) && w.value.is_some() && !w.same_value(&new));
                e.accept(grows, new);
                if let Some(w) = was { e.remember(w); }
                written.push(at);
                taken += 1;
            }
            _ if new.value.is_none() => if stat.is_some() && e.now.is_none() { e.now = Some(Reading { checked: false, file: String::new(), note: String::new(), print: String::new(), ..new }); },
            State::Differs => e.decline(grows, new),
            // seen, not decided and not certain: nothing that should be kept
            State::New | State::Update => {}
            State::Same if e.now.as_ref().is_some_and(|n| n.same_as(&new)) => if let Some(n) = &mut e.now {
                (n.date, n.checked) = (new.date, n.checked || new.checked);
                // the same value from fewer races is no news
                if new.sample.is_some_and(|x| n.sample.is_none_or(|y| x >= y)) { (n.sample, n.note) = (new.sample, new.note); }
                if n.said.is_empty() { (n.said, n.seen, n.sure, n.spot, n.print, n.taken) = (new.said, new.seen, new.sure, new.spot, new.print, new.taken); }
            },
            State::Same => e.remember(new),
            // a better number that was turned down before stays turned down
            State::Older => e.decline(grows, new),
        }
        if r.take || r.state != State::New { for o in &r.also { let o = o.reading(source, day); if e.now.as_ref().is_some_and(|n| !n.same_as(&o)) { if e.now.as_ref().is_some_and(|n| n.same_value(&o)) { e.remember(o); } else { e.decline(grows, o); } } } }
    }
    for side in [&mut racer.card.info, &mut racer.card.trading] { for p in side.picks.iter_mut().filter(|p| p.game == game) { if let Some((_, to)) = moved.iter().find(|m| m.0 == p.entry) { p.entry.clone_from(to); } } }
    if full > 0 && taken == 0 { return Err(format!("This game already has {} values, and there is no room for more.", LIMITS.entries)); }
    Ok(Taken { values: taken, left: full })
}

/// How many values were taken over, and how many had no room any more.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Taken { pub values: usize, pub left: usize }

/// What can be learned from a finished review: names the person assigned to another statistic, or confirmed although they were
/// not read clearly. Nothing means that the name is none of the known statistics.
pub fn lessons(g: &GameProfile, rows: &[Row]) -> Learned {
    let stats: Vec<Stat> = g.rules().map(|r| r.all().cloned().collect()).unwrap_or_default();
    let nothing = Learned::new();
    let names = Names::new(&stats, &nothing);
    rows.iter().filter(|r| r.take && !r.part && !r.said.trim().is_empty() && r.group == Group::Statistic).filter_map(|r| {
        let stat = g.stat(&r.key).map(|s| s.id.clone());
        let alone = names.of(&r.said, false);
        let known = alone.map(|m| stats[m.stat].id.clone());
        // a name the rules understand by themselves needs no lesson
        let plain = known == stat && alone.is_none_or(|m| m.off == 0 && !m.career && !m.single);
        (!plain && !(stat.is_none() && r.first.is_empty())).then(|| (normal::key(&r.said), Lesson { said: normal::readable(&r.said), stat }))
    }).collect()
}

/// A finding for a statistic of this game; nothing if there is none of that name. A file can prove more than the game shows.
pub fn known(game: &Game, id: &str, value: Value, note: &str) -> Option<Finding> {
    let s = game.any(id)?;
    Some(Finding { stat: Some(s.id.clone()), label: s.name.clone(), said: s.name.clone(), kind: s.kind, value: Some(value), unit: s.unit.clone(), sure: 100, note: note.into(), ..Finding::default() })
}

/// The same with the help of its name: money and times are written like any other number.
pub fn guess_for(label: &str, text: &str) -> (Kind, Value, String) {
    let (l, digits) = (plain(label), text.chars().any(|c| c.is_ascii_digit()));
    let kinds: &[Kind] = if ["money", "credits", "cash", "winnings"].iter().any(|w| l.contains(w)) { &[Kind::Money] }
        // "Times busted 14" is a count
        else if (l.contains("lap") || l.contains("time")) && text.contains(|c: char| c.is_alphabetic() || c == ':' || c == '.') { &[Kind::Lap, Kind::Duration] }
        else { &[] };
    kinds.iter().filter(|_| digits).find_map(|k| parse(*k, text, "", &[]).map(|p| (*k, p.value, p.unit))).unwrap_or_else(|| guess(text))
}

/// What a text from a table could be when nobody says: a number, a time, or words.
pub fn guess(text: &str) -> (Kind, Value, String) {
    let t = text.trim();
    for kind in [Kind::Percent, Kind::Speed, Kind::Distance] {
        let marked = match kind { Kind::Percent => t.ends_with('%'), _ => t.ends_with(|c: char| c.is_alphabetic()) && t.starts_with(|c: char| c.is_ascii_digit()) };
        if marked { if let Some(p) = parse(kind, t, "", &[]).filter(|p| p.exact && !p.unit.is_empty()) { return (kind, p.value, p.unit); } }
    }
    if t.contains(':') {
        if let Some(p) = parse(Kind::Lap, t, "", &[]).filter(|p| p.exact) { return (Kind::Lap, p.value, p.unit); }
        if let Some(p) = parse(Kind::Duration, t, "", &[]).filter(|p| p.exact) { return (Kind::Duration, p.value, p.unit); }
    }
    for kind in [Kind::Count, Kind::Number] { if let Some(p) = parse(kind, t, "", &[]).filter(|p| p.exact) { return (kind, p.value, p.unit); } }
    (Kind::Text, Value::Text(t.split_whitespace().collect::<Vec<_>>().join(" ")), String::new())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::{portfolio::portfolio, racer::Origin};

    fn source(kind: Origin, name: &str) -> Source { Source { kind, name: name.into() } }
    fn found(id: &str, v: f64, sure: u8) -> Finding { Finding { stat: Some(id.into()), kind: Kind::Count, value: Some(Value::Number(v)), seen: v.to_string(), said: id.into(), sure, ..Finding::default() } }
    fn haul(kind: Origin, findings: Vec<Finding>) -> Haul { Haul { source: source(kind, "x"), findings, ..Haul::default() } }
    /// A picture with a mark and a time of its own.
    fn picture(print: &str, taken: &str, findings: Vec<Finding>) -> Haul { Haul { source: source(Origin::Picture, ""), findings, files: vec![format!("{print}.png")], prints: vec![print.into()], taken: vec![taken.into()], ..Haul::default() } }
    fn two(a: Haul, b: Haul) -> Haul {
        let mut h = a;
        h.findings.extend(b.findings.into_iter().map(|f| Finding { from: 1, ..f }));
        h.files.extend(b.files); h.prints.extend(b.prints); h.taken.extend(b.taken);
        h
    }
    fn start() -> Racer { Racer { games: vec![GameProfile { key: "acc".into(), game: "assetto-corsa-competizione".into(), ..GameProfile::default() }], ..Racer::default() } }
    fn solar() -> Racer { Racer { games: vec![GameProfile { key: "acc".into(), game: "test-drive-unlimited-solar-crown".into(), ..GameProfile::default() }], ..Racer::default() } }
    fn entry<'a>(r: &'a Racer, id: &str) -> &'a Entry { r.games[0].entry(id).unwrap_or_else(|| panic!("{id}")) }
    fn value(r: &Racer, id: &str) -> f64 { entry(r, id).now.as_ref().unwrap().value.as_ref().unwrap().number().unwrap() }
    fn look(r: &Racer, h: &Haul) -> Vec<Row> { review(r, "acc", h).0 }
    fn put(r: &mut Racer, h: &Haul, rows: &[Row]) -> Result<usize, String> { take(r, "acc", &h.source, rows, "2026-12-29").map(|t| t.values) }
    /// As when the person only presses the button.
    fn import(r: &mut Racer, h: &Haul) -> Vec<State> { let rows = look(r, h); put(r, h, &rows).unwrap(); rows.iter().map(|r| r.state).collect() }

    #[test]
    fn nothing_is_taken_over_without_the_person() {
        let mut r = start();
        let h = haul(Origin::Picture, vec![found("wins", 12.0, 95), found("races", 300.0, 40)]);
        let rows = look(&r, &h);
        // what could not be read clearly is offered, but not chosen
        assert_eq!(rows.iter().map(|r| (r.key.as_str(), r.state, r.take)).collect::<Vec<_>>(), [("wins", State::New, true), ("races", State::New, false)]);
        assert!(r.games[0].entries.is_empty());
        assert_eq!(put(&mut r, &h, &rows), Ok(1));
        assert_eq!((value(&r, "wins"), r.games[0].entries.len()), (12.0, 1));
        assert!(take(&mut r, "gone", &Source::default(), &rows, "").is_err() && review(&r, "gone", &h).0.is_empty());
    }

    #[test]
    fn a_conflict_is_shown_and_both_values_are_kept() {
        let mut r = start();
        r.games[0].entries.push(Entry { key: "wins".into(), now: Some(Reading { value: Some(Value::Number(10.0)), date: "2026-01-01".into(), checked: true, ..Reading::default() }), ..Entry::default() });
        let table = haul(Origin::File, vec![found("wins", 12.0, 100)]);
        let mut rows = look(&r, &table);
        assert_eq!((rows[0].state, rows[0].take, rows[0].now.as_ref().unwrap().value.clone()), (State::Differs, false, Some(Value::Number(10.0))));
        // keeping the old value remembers what the other source said, and that it was turned down
        put(&mut r, &table, &rows).unwrap();
        assert_eq!((value(&r, "wins"), entry(&r, "wins").others[0].value.clone(), entry(&r, "wins").others[0].declined), (10.0, Some(Value::Number(12.0)), true));
        assert_eq!(look(&r, &table)[0].state, State::Older);
        // choosing the new one keeps the old in the history
        rows[0].take = true;
        put(&mut r, &table, &rows).unwrap();
        assert_eq!((value(&r, "wins"), entry(&r, "wins").others.len(), entry(&r, "wins").others[0].source.kind), (12.0, 1, Origin::Typed));
        // the same kind of source again, with more wins, is an update; repeating it changes nothing
        let rows = look(&r, &haul(Origin::File, vec![found("wins", 13.0, 100)]));
        assert_eq!((rows[0].state, rows[0].take), (State::Update, true));
        assert_eq!(look(&r, &table)[0].state, State::Same);
        // fewer wins than before are no update, even from the same source
        let rows = look(&r, &haul(Origin::File, vec![found("wins", 2.0, 100)]));
        assert_eq!((rows[0].state, rows[0].take), (State::Differs, false));
    }

    #[test]
    fn a_name_without_a_value_changes_no_value() {
        let mut r = start();
        r.games[0].entries.push(Entry { key: "wins".into(), now: Some(Reading { value: Some(Value::Number(10.0)), ..Reading::default() }), ..Entry::default() });
        let h = haul(Origin::Picture, vec![Finding { value: None, sure: 0, ..found("wins", 0.0, 0) }]);
        let rows = look(&r, &h);
        assert_eq!((rows[0].state, rows[0].take, rows[0].value.clone()), (State::Differs, false, None));
        assert_eq!(put(&mut r, &h, &rows), Ok(0));
        assert_eq!((value(&r, "wins"), entry(&r, "wins").others.len()), (10.0, 0));
        // a statistic of the game that had no value anywhere is noted as such, and is not zero; an unknown name is not kept
        let h = haul(Origin::Picture, vec![Finding { value: None, sure: 0, ..found("laps", 0.0, 0) }, Finding { stat: None, label: "Tickets".into(), value: None, ..found("laps", 0.0, 0) }]);
        let rows = look(&r, &h);
        assert_eq!(put(&mut r, &h, &rows), Ok(0));
        assert_eq!((r.games[0].entries.len(), entry(&r, "laps").now.as_ref().map(|n| (n.value.clone(), n.source.kind, n.checked))), (2, Some((None, Origin::Picture, false))));
    }

    #[test]
    fn a_car_needs_no_value() {
        let mut r = start();
        let h = haul(Origin::File, vec![Finding { group: Group::Vehicle, label: "Mazda RX-7".into(), sure: 100, ..Finding::default() }]);
        let rows = look(&r, &h);
        assert_eq!((rows[0].take, put(&mut r, &h, &rows)), (true, Ok(1)));
        assert_eq!(look(&r, &h)[0].state, State::Same);
    }

    #[test]
    fn two_answers_in_one_import_are_not_decided_by_chance() {
        let rows = look(&start(), &haul(Origin::Picture, vec![found("wins", 12.0, 85), found("wins", 72.0, 95), found("laps", 5.0, 90), found("laps", 5.0, 60)]));
        assert_eq!(rows.len(), 2);
        assert!(!rows[0].take && rows[0].value == Some(Value::Number(72.0)) && rows[0].note.contains("12") && rows[0].also[0].value == Some(Value::Number(12.0)));
        assert!(rows[1].take && rows[1].sure == 90);
    }

    #[test]
    fn own_entries_are_found_again_by_their_name() {
        let mut r = start();
        let mine = |v| Finding { group: Group::Record, label: "Monza, Porsche".into(), kind: Kind::Lap, value: Some(Value::Number(v)), sure: 100, ..Finding::default() };
        for v in [108.5, 107.9] { import(&mut r, &haul(Origin::Game, vec![mine(v)])); }
        let e = &r.games[0].entries;
        assert_eq!((e.len(), e[0].key.as_str(), e[0].now.as_ref().unwrap().value.clone(), e[0].others.len()), (1, "own-1", Some(Value::Number(107.9)), 1));
        // a slower lap never takes the place of the best one, and is nothing to decide about
        assert_eq!(look(&r, &haul(Origin::Game, vec![mine(109.0)])).iter().map(|r| (r.state, r.take)).collect::<Vec<_>>(), [(State::Older, false)]);
    }

    #[test]
    fn the_same_picture_never_counts_twice() {
        let mut r = solar();
        let first = picture("a", "2026-12-30 00:12", vec![found("wins", 1057.0, 98), found("races", 1495.0, 98)]);
        assert_eq!(import(&mut r, &first), [State::New, State::New]);
        assert_eq!(import(&mut r, &first), [State::Same, State::Same]);
        // twice in one import, under another name
        let copy = Haul { files: vec!["copy.png".into()], ..first.clone() };
        let (rows, notes) = review(&r, "acc", &two(first.clone(), copy));
        assert_eq!((rows.len(), notes), (2, vec!["copy.png is the same picture as a.png and counts once.".to_string()]));
        assert_eq!((value(&r, "wins"), entry(&r, "wins").others.len()), (1057.0, 0));
        assert_eq!(portfolio(&r).sums.iter().find(|s| s.id == "wins").unwrap().total, 1057.0);
        // the same picture for another game is said
        r.games.push(GameProfile { key: "nfs-heat".into(), game: "nfs-heat".into(), ..GameProfile::default() });
        assert!(review(&r, "nfs-heat", &first).1[0].contains("already imported into Test Drive Unlimited"));
    }

    #[test]
    fn the_order_of_importing_makes_no_difference() {
        let day = |n: &str, wins: f64| picture(n, &format!("2026-12-{n} 10:00"), vec![found("wins", wins, 98), Finding { kind: Kind::Money, ..found("money", 5000.0 - wins, 98) }]);
        let (a, b, c) = (day("01", 100.0), day("02", 140.0), day("03", 150.0));
        let mut seen = Vec::new();
        for order in [[&a, &b, &c], [&c, &b, &a], [&b, &c, &a], [&c, &a, &b]] {
            let mut r = solar();
            for h in order { import(&mut r, h); }
            // a total is the highest, and money is what the newest picture shows
            seen.push((value(&r, "wins"), value(&r, "money"), entry(&r, "wins").others.len()));
        }
        assert!(seen.iter().all(|s| *s == (150.0, 4850.0, 2)), "{seen:?}");
        // all in one import: the same result, and no contradiction
        let mut r = solar();
        let rows = look(&r, &two(b.clone(), c.clone()));
        assert!(rows.iter().all(|r| r.take && r.note.is_empty()), "{rows:?}");
        import(&mut r, &two(b, c));
        assert_eq!((value(&r, "wins"), value(&r, "money")), (150.0, 4850.0));
    }

    #[test]
    fn taking_a_picture_away_brings_back_what_was_there_before() {
        let mut r = solar();
        let (old, new) = (picture("a", "2026-12-01 10:00", vec![found("wins", 100.0, 98)]), picture("b", "2026-12-02 10:00", vec![found("wins", 140.0, 98), found("races", 300.0, 98)]));
        import(&mut r, &old);
        import(&mut r, &new);
        let places = r.games[0].places();
        assert_eq!(places.iter().map(|p| (p.file.as_str(), p.values, p.counts)).collect::<Vec<_>>(), [("b.png", 2, 2), ("a.png", 1, 0)]);
        assert_eq!(r.games[0].drop_place(&places[0].id), 2);
        assert_eq!((value(&r, "wins"), r.games[0].entries.len(), portfolio(&r).sums.iter().map(|s| (s.id.as_str(), s.total)).collect::<Vec<_>>()), (100.0, 1, vec![("wins", 100.0)]));
        assert_eq!((r.games[0].drop_place(&places[1].id), r.games[0].entries.len(), portfolio(&r).sums.len()), (1, 0, 0));
        // what was typed is never taken away with a picture
        import(&mut r, &old);
        r.games[0].entries[0].accept(Growth::Up, Reading { value: Some(Value::Number(101.0)), checked: true, ..Reading::default() });
        assert_eq!((r.games[0].drop_place(&places[1].id), value(&r, "wins")), (1, 101.0));
    }

    #[test]
    fn a_value_turned_down_does_not_come_back_by_itself() {
        let mut r = solar();
        import(&mut r, &picture("a", "2026-12-01 10:00", vec![found("wins", 100.0, 98)]));
        // a digit too many: the person says no
        let bad = picture("b", "2026-12-02 10:00", vec![found("wins", 1057.0, 98)]);
        let mut rows = look(&r, &bad);
        assert!(!rows[0].take && rows[0].note.contains("Several times"), "{:?}", rows[0]);
        rows[0].state = State::Differs;
        put(&mut r, &bad, &rows).unwrap();
        assert_eq!((value(&r, "wins"), look(&r, &bad)[0].state), (100.0, State::Older));
        // and taking the first picture away does not make it count without being asked, as long as there is another
        import(&mut r, &picture("c", "2026-12-03 10:00", vec![found("wins", 110.0, 98)]));
        let c = r.games[0].places().iter().find(|p| p.file == "c.png").unwrap().id.clone();
        r.games[0].drop_place(&c);
        assert_eq!(value(&r, "wins"), 100.0);
    }

    #[test]
    fn values_that_cannot_be_right_are_not_taken_over() {
        let rows = look(&solar(), &picture("a", "", vec![found("races", 95.0, 98), found("wins", 1057.0, 98), found("vehicles", 84.0, 98)]));
        assert_eq!(rows.iter().map(|r| (r.key.as_str(), r.take)).collect::<Vec<_>>(), [("races", false), ("wins", false), ("vehicles", true)]);
        assert!(rows[0].note.contains("More wins (1,057) than races (95)"));
    }

    #[test]
    fn an_entry_of_an_earlier_version_becomes_the_statistic_it_means() {
        // how version 2.2.0 kept the owner's own pictures, with the places mixed up
        let mut r = solar();
        r.games[0].entries.push(Entry { key: "own-1".into(), label: "Number of I st place finishes".into(), kind: Kind::Count, now: Some(Reading { value: Some(Value::Number(76.0)), source: source(Origin::Picture, ""), file: "a.png".into(), date: "2026-12-28".into(), ..Reading::default() }), ..Entry::default() });
        r.card.info.picks = vec![crate::model::racer::Pick { game: "acc".into(), entry: "own-1".into() }];
        let rows = look(&r, &picture("a", "2026-12-30 00:12", vec![found("wins", 1057.0, 98)]));
        assert_eq!((rows.len(), rows[0].state, rows[0].now.is_some()), (1, State::Update, true));
        let mut rows = rows;
        rows[0].take = true;
        put(&mut r, &picture("a", "", vec![]), &rows).unwrap();
        assert_eq!((r.games[0].entries.len(), value(&r, "wins"), r.card.info.picks[0].entry.as_str(), entry(&r, "wins").label.as_str()), (1, 1057.0, "wins", ""));
    }

    #[test]
    fn what_the_person_corrects_is_learned() {
        let r = solar();
        let row = |said: &str, first: &str, key: &str| Row { said: said.into(), first: first.into(), key: key.into(), take: true, ..Row::default() };
        let l = lessons(&r.games[0], &[row("Events crushed", "", "wins"), row("Number of races completed", "races", "races"), row("Total races", "races", "own-1"), row("Tickets", "", "")]);
        assert_eq!(l.values().map(|l| (l.said.as_str(), l.stat.as_deref())).collect::<Vec<_>>(), [("Events crushed", Some("wins")), ("Total races", None)]);
        let stats: Vec<Stat> = r.games[0].rules().unwrap().all().cloned().collect();
        assert_eq!(Names::new(&stats, &l).of("EVENTS CRUSHED:", false).map(|m| stats[m.stat].id.clone()).as_deref(), Some("wins"));
        assert!(Names::new(&stats, &l).of("Total races", false).is_none());
    }

    #[test]
    fn two_lines_of_one_name_are_a_question_and_neither_is_lost() {
        let mut r = start();
        let own = |v: f64| Finding { label: "Challenges in Ibiza".into(), said: "Challenges in Ibiza".into(), kind: Kind::Count, value: Some(Value::Number(v)), seen: v.to_string(), sure: 70, ..Finding::default() };
        let h = haul(Origin::File, vec![own(31.0), own(12.0)]);
        let mut rows = look(&r, &h);
        assert!(rows.len() == 1 && rows[0].also.len() == 1 && rows[0].note.contains("Another place says"), "{rows:?}");
        rows[0].take = true;
        put(&mut r, &h, &rows).unwrap();
        assert_eq!((r.games[0].entries.len(), r.games[0].entries[0].others.len()), (1, 1));
        // the same through two rows that the person has given one name
        let mut r = start();
        let row = |v: f64| Row { label: "Mine".into(), kind: Kind::Count, value: Some(Value::Number(v)), take: true, ..Row::default() };
        put(&mut r, &h, &[row(31.0), row(12.0)]).unwrap();
        assert_eq!((r.games[0].entries.len(), r.games[0].entries[0].readings().count()), (1, 2));
    }

    #[test]
    fn something_of_ones_own_stays_that() {
        let mut r = start();
        let h = haul(Origin::File, vec![found("wins", 12.0, 100)]);
        // the person says: these are not the wins
        let mut rows = look(&r, &h);
        (rows[0].key, rows[0].label) = (String::new(), "Race wins".into());
        put(&mut r, &h, &rows).unwrap();
        assert!(r.games[0].entries[0].apart && r.games[0].other_names().is_empty());
        let later = haul(Origin::File, vec![found("wins", 40.0, 100)]);
        import(&mut r, &later);
        assert_eq!((r.games[0].entries.len(), value(&r, "wins")), (2, 40.0));
        // under a heading such as ONLINE nothing is learned about the name itself
        let mut part = rows.clone();
        assert_eq!(lessons(&r.games[0], &part).len(), 1);
        part[0].part = true;
        assert!(lessons(&r.games[0], &part).is_empty());
    }

    #[test]
    fn a_folder_read_again_never_lowers_a_total_without_a_question() {
        let mut r = start();
        let of = |v: f64| Haul { files: vec!["C:/results/last.json".into()], checked: true, ..haul(Origin::Game, vec![found("races", v, 100)]) };
        import(&mut r, &of(4.0));
        // the older results were deleted meanwhile
        let rows = look(&r, &of(1.0));
        assert!(!rows[0].take && rows[0].state == State::Differs, "{rows:?}");
        put(&mut r, &of(1.0), &rows).unwrap();
        assert_eq!(value(&r, "races"), 4.0);
    }

    #[test]
    fn a_question_answered_with_no_is_not_asked_again() {
        let mut r = start();
        r.games[0].entries.push(Entry { key: "own-1".into(), label: "Races won".into(), kind: Kind::Count, now: Some(Reading { value: Some(Value::Number(76.0)), checked: true, ..Reading::default() }), ..Entry::default() });
        let h = haul(Origin::Picture, vec![found("wins", 1057.0, 98)]);
        let rows = look(&r, &h);
        assert!(!rows[0].take, "{rows:?}");
        put(&mut r, &h, &rows).unwrap();
        assert_eq!((r.games[0].entries.len(), r.games[0].entries[0].key.as_str(), r.games[0].entries[0].others.len()), (1, "own-1", 1));
        assert_eq!(look(&r, &h)[0].state, State::Older);
    }

    #[test]
    fn a_long_list_is_quick_and_a_full_game_says_so() {
        let mut r = solar();
        let many: Vec<Finding> = (0..350).map(|i| Finding { label: format!("Thing number {i}"), kind: Kind::Count, value: Some(Value::Number(f64::from(i))), sure: 100, ..Finding::default() }).collect();
        let h = haul(Origin::File, many);
        let start = std::time::Instant::now();
        let mut rows = look(&r, &h);
        for x in &mut rows { x.take = true; }
        let took = take(&mut r, "acc", &h.source, &rows, "2026-12-29").unwrap();
        assert_eq!((took.values, took.left), (LIMITS.entries, 350 - LIMITS.entries));
        assert!(start.elapsed().as_secs() < 5, "{:?}", start.elapsed());
        assert!(put(&mut r, &h, &[Row { label: "One more".into(), take: true, ..Row::default() }]).unwrap_err().contains("no room"));
    }

    #[test]
    fn unlabelled_texts_are_recognised_by_their_form() {
        for (text, kind) in [("1,284", Kind::Count), ("3.24", Kind::Number), ("88%", Kind::Percent), ("1:47.329", Kind::Lap), ("12:30:00", Kind::Duration), ("412 km", Kind::Distance), ("212 mph", Kind::Speed), ("Porsche 911", Kind::Text), ("A", Kind::Text)] { assert_eq!(guess(text).0, kind, "{text}"); }
    }
}
