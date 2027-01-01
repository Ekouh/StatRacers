//! Aggregation: all games of a driver together. Totals are added up, the best of all bests counts, and percentages are worked
//! out again from the totals; what only means something in its own game stays there. Everything is calculated from the values
//! of the games whenever it is asked for, so nothing can be out of date or counted twice. Each result lists what it is made of
//! and what was left out, so anyone can check it.
use super::{games::{registry, Common, How, Stat}, racer::{Entry, GameProfile, Group, Racer, Reading}, settle::{beats, doubts, reach}, value::{convert, grouped, Kind, Value}};
use serde::Serialize;
use std::{cmp::Ordering, collections::HashMap};

/// One original value, as the game or service gave it.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Part {
    pub game: String, pub title: String, pub platform: String, pub entry: String, pub label: String, pub kind: Kind, pub reading: Reading,
    /// What it brings to the result, in the result's unit.
    pub adds: f64,
    /// How the program came to the value: typed, detected, confirmed, corrected, direct or inferred.
    pub state: &'static str,
    /// For values that were worked out: from what, in words.
    pub from: String,
}

/// A value that is there, or could be, but does not count, and why.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Left { pub game: String, pub title: String, pub platform: String, pub entry: String, pub kind: Kind, pub reading: Option<Reading>, pub why: String }

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Sum { pub id: String, pub name: String, pub means: String, pub kind: Kind, pub unit: String, pub how: How, pub total: f64, /** The calculation in words. */ pub work: String, pub parts: Vec<Part>, pub left: Vec<Left> }

/// Something the person should look at, because it cannot be right or is not certain.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Question { pub game: String, pub title: String, pub entry: String, pub text: String }

#[derive(Debug, Default, Serialize)]
pub struct Portfolio {
    pub games: usize,
    pub sums: Vec<Sum>,
    pub questions: Vec<Question>,
    /// Ratings, ranks and levels: listed by game, never added up or compared.
    pub ranks: Vec<Part>,
    pub records: Vec<Part>,
    pub achievements: Vec<Part>,
    pub vehicles: Vec<Part>,
    /// Everything else, so that nothing the person entered is left out.
    pub others: Vec<Part>,
}

/// One career in one game. A game that is in the list twice, from files of earlier versions, is one career unless the
/// person says that they are two.
pub struct Career<'a> { pub games: Vec<&'a GameProfile>, /** For each game the entry and the statistic behind each common one. */ places: Vec<HashMap<&'static str, (usize, &'static Stat)>> }

/// A value of one career for a common statistic.
#[derive(Clone, Copy)]
pub struct Found<'a> { pub game: &'a GameProfile, pub entry: &'a Entry, stat: &'static Stat, pub now: &'a Reading }

/// Looked up once for each game, because every total and every driver statistic asks for it.
fn places(g: &GameProfile) -> HashMap<&'static str, (usize, &'static Stat)> {
    let mut out = HashMap::new();
    let listed = g.entries.iter().enumerate().filter_map(|(i, e)| Some((i, g.stat(&e.key)?)));
    for (i, s) in listed.chain(g.other_names()) { if let Some(c) = s.common.as_deref() { out.entry(c).or_insert((i, s)); } }
    out
}

pub fn careers(r: &Racer) -> Vec<Career<'_>> {
    let mut out: Vec<Career> = Vec::new();
    for g in &r.games {
        let same = |c: &&mut Career| !g.separate && !c.games[0].separate && !g.game.is_empty() && c.games[0].game == g.game;
        match out.iter_mut().find(same) { Some(c) => { c.games.push(g); c.places.push(places(g)); } None => out.push(Career::of(g)) }
    }
    out
}

impl<'a> Career<'a> {
    /// One game by itself.
    pub fn of(g: &'a GameProfile) -> Self { Self { games: vec![g], places: vec![places(g)] } }
    pub fn title(&self) -> &'a str { self.games[0].title() }
    /// Every value there is for a common statistic, the one that counts first.
    fn all(&self, common: &str) -> Vec<Found<'a>> {
        let mut out: Vec<Found> = Vec::new();
        for (g, places) in self.games.iter().zip(&self.places) { if let Some((i, stat)) = places.get(common) { if let Some(now) = &g.entries[*i].now { out.push(Found { game: g, entry: &g.entries[*i], stat, now }); } } }
        out.sort_by(|a, b| b.counts().cmp(&a.counts()).then_with(|| if beats(a.stat.growth(), b.now, a.now) { Ordering::Greater } else if beats(a.stat.growth(), a.now, b.now) { Ordering::Less } else { Ordering::Equal }));
        out
    }
    /// The value that counts, if one does.
    pub fn find(&self, common: &str) -> Option<Found<'a>> { self.all(common).into_iter().next().filter(Found::counts) }
    pub fn number(&self, common: &str) -> Option<f64> { self.find(common).and_then(|f| f.number()) }
    /// First, second and third places make the podiums, when the game shows all three and no podiums.
    fn inferred(&self, common: &str) -> Option<Part> {
        // podiums that are there but hidden or unclear are not brought in by the back door
        if common != "podiums" || self.all("podiums").iter().any(|f| f.counts() || f.entry.hidden || f.now.is_doubtful()) { return None; }
        let [a, b, c] = ["wins", "second-places", "third-places"].map(|s| self.find(s));
        let (a, b, c) = (a?, b?, c?);
        if reach(&a.now.source) != reach(&b.now.source) || reach(&a.now.source) != reach(&c.now.source) { return None; }
        let (x, y, z) = (a.number()?, b.number()?, c.number()?);
        Some(Part { entry: String::new(), label: "Podiums".into(), kind: Kind::Count, adds: x + y + z, state: "inferred", from: format!("{} first + {} second + {} third places", grouped(x), grouped(y), grouped(z)), reading: Reading { value: Some(Value::Number(x + y + z)), ..a.now.clone() }, ..a.part() })
    }
    /// A total as it is needed for a percentage.
    pub fn total(&self, common: &str) -> Option<Part> { self.find(common).and_then(|f| f.number().map(|v| Part { adds: v, ..f.part() })).or_else(|| self.inferred(common)) }
}

impl Found<'_> {
    pub fn number(&self) -> Option<f64> { convert(self.now.value.as_ref()?.number()?, &self.now.unit, &registry().common(self.stat.common.as_deref()?)?.unit) }
    fn counts(&self) -> bool { !self.entry.hidden && !self.now.is_doubtful() && if matches!(self.stat.kind, Kind::Text | Kind::Grade) { self.now.value.is_some() } else { self.number().is_some() } }
    fn part(&self) -> Part { part(self.game, self.entry, self.now) }
    fn left(&self, why: &str) -> Left { Left { game: self.game.key.clone(), title: self.game.title().into(), platform: self.game.platform.clone(), entry: self.entry.key.clone(), kind: self.stat.kind, reading: Some(self.now.clone()), why: why.into() } }
    fn why_not(&self) -> &'static str {
        if self.entry.hidden { "You have hidden it." }
        else if self.now.value.is_none() { "No value." }
        else if self.now.is_doubtful() { "Not read clearly. It counts once you have looked at it." }
        else { "Its unit cannot be converted." }
    }
}

fn part(g: &GameProfile, e: &Entry, now: &Reading) -> Part {
    let rule = g.stat(&e.key);
    Part { game: g.key.clone(), title: g.title().into(), platform: g.platform.clone(), entry: e.key.clone(), label: rule.map_or(&e.label, |r| &r.name).clone(), kind: e.kind(rule), reading: now.clone(), adds: 0.0, state: now.state(), from: String::new() }
}

/// In the unit most of the games use; when there is no such unit, in the usual one.
fn result(c: &Common, mut total: f64, work: String, mut parts: Vec<Part>, left: Vec<Left>) -> Sum {
    let mut unit = c.unit.clone();
    if matches!(c.kind, Kind::Distance | Kind::Speed) {
        let count = |u: &str| parts.iter().filter(|p| p.reading.unit == u).count();
        if let Some(u) = parts.iter().map(|p| p.reading.unit.clone()).find(|u| count(u) * 2 > parts.len() && *u != c.unit) {
            if let Some(t) = convert(total, &c.unit, &u) { total = t; for p in &mut parts { p.adds = convert(p.adds, &c.unit, &u).unwrap_or(p.adds); } unit = u; }
        }
    }
    Sum { id: c.id.clone(), name: c.name.clone(), means: c.means.clone(), kind: c.kind, unit, how: c.how, total, work, parts, left }
}

/// Totals and personal bests.
fn together(c: &Common, all: &[Career]) -> Option<Sum> {
    let (mut parts, mut left) = (Vec::new(), Vec::new());
    for career in all {
        let found = career.all(&c.id);
        let mut rest = &found[..];
        if let Some(p) = found.first().filter(|f| f.counts()).and_then(|f| f.number().map(|v| Part { adds: v, ..f.part() })) { parts.push(p); rest = &found[1..]; }
        else if let Some(p) = career.inferred(&c.id) { parts.push(p); }
        left.extend(rest.iter().map(|f| f.left(if f.counts() { "The same game is in the list twice, and the other value is the better one. If they are two careers, say so on the page of the game." } else { f.why_not() })));
    }
    if parts.is_empty() { return None; }
    let (total, work) = if c.how == How::Best {
        parts.sort_by(|a: &Part, b| b.adds.total_cmp(&a.adds));
        (parts[0].adds, if parts.len() > 1 { format!("The best of {} games, reached in {}.", parts.len(), parts[0].title) } else { String::new() })
    } else {
        let total = parts.iter().map(|p| p.adds).sum();
        (total, if parts.len() > 1 && parts.len() <= 8 && c.kind == Kind::Count { format!("{} = {}", parts.iter().map(|p| grouped(p.adds)).collect::<Vec<_>>().join(" + "), grouped(total)) } else { String::new() })
    };
    Some(result(c, total, work, parts, left))
}

/// When two numbers were not seen on the same day, for telling the person what a percentage is made of.
fn days(a: &Reading, b: &Reading) -> Option<(String, String)> {
    let day = |r: &Reading| if r.source.kind == super::racer::Origin::Typed { None } else { r.when().get(..10).map(String::from) };
    let (a, b) = (day(a)?, day(b)?);
    (a != b).then_some((a, b))
}

/// Percentages: from the totals of the games that have both numbers, never from other percentages.
fn rate(c: &Common, all: &[Career]) -> Option<Sum> {
    let [share, whole] = &c.of[..] else { return None };
    let name = |id: &str| registry().common(id).map_or("", |c| &c.name).to_lowercase();
    let (mut parts, mut left, mut sums) = (Vec::new(), Vec::new(), (0.0, 0.0));
    for career in all {
        let shown = career.all(&c.id);
        match (career.total(share), career.total(whole)) {
            (Some(a), Some(b)) if b.adds > 0.0 && a.adds <= b.adds && reach(&a.reading.source) == reach(&b.reading.source) => {
                sums = (sums.0 + a.adds, sums.1 + b.adds);
                let own = a.adds / b.adds * 100.0;
                parts.push(Part { label: c.name.clone(), kind: c.kind, adds: own, state: "inferred", from: format!("{} {} of {} {}{}", grouped(a.adds), name(share), grouped(b.adds), name(whole), days(&a.reading, &b.reading).map_or_else(String::new, |(x, y)| format!(". Not from the same day: {} of {x}, {} of {y}", name(share), name(whole)))), reading: Reading { value: Some(Value::Number((own * 10.0).round() / 10.0)), unit: "%".into(), ..b.reading.clone() }, ..b });
            }
            (Some(a), Some(b)) => left.push(Left { game: b.game.clone(), title: b.title.clone(), platform: b.platform.clone(), entry: b.entry.clone(), kind: c.kind, reading: None, why: if b.adds <= 0.0 { format!("No {}.", name(whole)) } else if a.adds > b.adds { format!("{} {} of {} {} cannot be.", grouped(a.adds), name(share), grouped(b.adds), name(whole)) } else { format!("The {} and the {} come from sources that know a different part of the career.", name(share), name(whole)) } }),
            _ => left.extend(shown.first().map(|f| f.left(&format!("The game shows a percentage, but not both the {} and the {} behind it.", name(share), name(whole))))),
        }
    }
    if parts.is_empty() { return None; }
    let total = sums.0 / sums.1 * 100.0;
    Some(result(c, total, format!("{} {} ÷ {} {}", grouped(sums.0), name(share), grouped(sums.1), name(whole)), parts, left))
}

/// What does not fit together or is not certain, game by game.
fn questions(r: &Racer, all: &[Career]) -> Vec<Question> {
    let mut out = Vec::new();
    for career in all {
        let g = career.games[0];
        for d in doubts(&|id| career.number(id)) {
            let entry = d.about.iter().find_map(|id| career.find(id)).map(|f| (f.game.key.clone(), f.entry.key.clone()));
            if let Some((game, entry)) = entry { out.push(Question { game, title: g.title().into(), entry, text: d.text }); }
        }
        if career.games.len() > 1 { out.push(Question { game: career.games[1].key.clone(), title: g.title().into(), entry: String::new(), text: format!("This game is in your list {}. The better value of each statistic counts once.", if career.games.len() == 2 { "twice".into() } else { format!("{} times", career.games.len()) }) }); }
    }
    for g in &r.games {
        for e in g.entries.iter().filter(|e| !e.hidden) {
            let Some(now) = &e.now else { continue };
            let grows = g.stat(&e.key).map_or_else(|| super::games::growth(e.kind, None), Stat::growth);
            let name = g.stat(&e.key).map_or(&e.label, |s| &s.name);
            let ask = |text: String| Question { game: g.key.clone(), title: g.title().into(), entry: e.key.clone(), text };
            if now.is_doubtful() { out.push(ask(format!("{name} was not read clearly.", ))); }
            else if grows != super::games::Growth::Latest && now.source.kind != super::racer::Origin::Typed { if let Some(o) = e.others.iter().find(|o| !o.declined && !o.is_doubtful() && beats(grows, o, now)) { if let Some(v) = o.value.as_ref().and_then(Value::number) { out.push(ask(format!("{name}: an earlier value is better ({}).", grouped(v)))); } } }
        }
    }
    // the same picture in two games: one of them has values that are not its own
    let mut seen: HashMap<&str, (&str, &str)> = HashMap::new();
    let mut told = std::collections::HashSet::new();
    for g in &r.games {
        for e in &g.entries {
            for p in e.now.iter().map(|n| n.print.as_str()).filter(|p| !p.is_empty()) {
                let (first, title) = *seen.entry(p).or_insert((g.key.as_str(), g.title()));
                if first != g.key && g.title() != title && told.insert((p, g.key.as_str())) { out.push(Question { game: g.key.clone(), title: g.title().into(), entry: e.key.clone(), text: format!("The same picture was imported into {title} too, so its values count twice.") }); }
            }
        }
    }
    out
}

pub fn portfolio(r: &Racer) -> Portfolio {
    let all = careers(r);
    let mut p = Portfolio { games: all.len(), questions: questions(r, &all), ..Portfolio::default() };
    p.sums = registry().common.iter().filter_map(|c| match c.how { How::Add | How::Best => together(c, &all), How::Rate => rate(c, &all), How::Apart => None }).collect();
    let summed: std::collections::HashSet<(String, String)> = p.sums.iter().flat_map(|s| s.parts.iter().map(|x| (x.game.clone(), x.entry.clone())).chain(s.left.iter().map(|x| (x.game.clone(), x.entry.clone())))).collect();
    for g in &r.games {
        for e in g.entries.iter().filter(|e| !e.hidden) {
            let Some(now) = &e.now else { continue };
            let list = match e.group {
                Group::Record => &mut p.records,
                Group::Achievement => &mut p.achievements,
                Group::Vehicle => &mut p.vehicles,
                Group::Statistic => {
                    let rule = g.stat(&e.key);
                    if rule.and_then(|s| s.common.as_deref()) == Some("favourite-car") { &mut p.vehicles }
                    else if summed.contains(&(g.key.clone(), e.key.clone())) { continue }
                    else if matches!(e.kind(rule), Kind::Grade | Kind::Level) || (rule.is_some_and(|s| s.common.is_none()) && e.kind(rule) == Kind::Number) { &mut p.ranks }
                    else { &mut p.others }
                }
            };
            if now.value.is_some() || e.group != Group::Statistic { list.push(part(g, e, now)); }
        }
    }
    p
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::racer::{Origin, Source};

    fn game(id: &str, entries: &[(&str, Option<Value>, &str)]) -> GameProfile {
        GameProfile { key: id.into(), game: id.into(), entries: entries.iter().map(|(k, v, u)| Entry { key: (*k).into(), now: Some(Reading { value: v.clone(), unit: (*u).into(), ..Reading::default() }), ..Entry::default() }).collect(), ..GameProfile::default() }
    }
    fn n(v: f64) -> Option<Value> { Some(Value::Number(v)) }
    fn sum<'a>(p: &'a Portfolio, id: &str) -> &'a Sum { p.sums.iter().find(|s| s.id == id).unwrap_or_else(|| panic!("{id}")) }
    fn has(p: &Portfolio, id: &str) -> bool { p.sums.iter().any(|s| s.id == id) }

    #[test]
    fn comparable_values_are_added_and_stay_traceable() {
        let mut r = Racer { games: vec![
            game("iracing", &[("wins", n(12.0), ""), ("races", n(300.0), ""), ("safety-oval", n(3.4), ""), ("irating-oval", n(2150.0), "")]),
            game("nfs-heat", &[("wins", n(40.0), ""), ("races", None, ""), ("distance", n(100.0), "mi"), ("rep-level", n(50.0), "")]),
            game("gran-turismo-7", &[("distance", n(1000.0), "km"), ("driver-rating", Some(Value::Text("A".into())), ""), ("wins", n(0.0), "")]),
        ], ..Racer::default() };
        let p = portfolio(&r);
        assert_eq!((sum(&p, "wins").total, sum(&p, "wins").parts.len(), sum(&p, "wins").work.as_str()), (52.0, 3, "12 + 40 + 0 = 52"));
        assert!((sum(&p, "distance").total - 1160.9344).abs() < 1e-6 && sum(&p, "distance").parts[0].reading.unit == "mi");
        // a missing value is named, not counted as zero
        assert_eq!((sum(&p, "races").total, sum(&p, "races").left.iter().map(|l| (l.title.as_str(), l.why.as_str())).collect::<Vec<_>>()), (300.0, vec![("Need for Speed Heat", "No value.")]));
        // ratings of different games stand side by side and are never one number
        assert_eq!(p.ranks.iter().map(|x| x.label.as_str()).collect::<Vec<_>>(), ["Safety Rating Oval", "iRating Oval", "REP Level", "Driver Rating"]);
        assert!(p.sums.iter().all(|s| !s.name.contains("Rating")));
        r.games[1].entries[0].hidden = true;
        let p = portfolio(&r);
        assert_eq!((sum(&p, "wins").total, sum(&p, "wins").left[0].why.as_str()), (12.0, "You have hidden it."));
        assert!(portfolio(&Racer::default()).sums.is_empty());
        // what every result says it is made of makes the result
        for s in p.sums.iter().filter(|s| s.how == How::Add) { assert!((s.parts.iter().map(|x| x.adds).sum::<f64>() - s.total).abs() < 1e-9, "{}", s.id); }
        // taking a game away takes its share away
        r.games.remove(0);
        assert_eq!(sum(&portfolio(&r), "wins").total, 0.0);
    }

    #[test]
    fn games_of_ones_own_count_and_nothing_is_left_out() {
        let mut mine = game("", &[("wins", n(4.0), ""), ("top-speed", n(212.0), "mph"), ("distance", n(5.0), "leagues")]);
        (mine.key, mine.name) = ("own-game".into(), "Kart League 3000".into());
        mine.entries.push(Entry { key: "own-1".into(), label: "Tickets".into(), kind: Kind::Count, now: Some(Reading { value: n(31.0), ..Reading::default() }), ..Entry::default() });
        let p = portfolio(&Racer { games: vec![mine, game("nfs-heat", &[("wins", n(40.0), ""), ("times-busted", n(3.0), "")])], ..Racer::default() });
        assert_eq!((p.sums[0].id.as_str(), p.sums[0].total, p.sums[0].parts[0].title.as_str()), ("wins", 44.0, "Kart League 3000"));
        assert_eq!(p.others.iter().map(|x| x.label.as_str()).collect::<Vec<_>>(), ["Distance driven", "Tickets", "Times busted"]);
    }

    #[test]
    fn bests_are_compared_and_percentages_worked_out_again() {
        let p = portfolio(&Racer { games: vec![
            game("nfs-heat", &[("wins", n(11.0), ""), ("races", n(37.0), ""), ("win-rate", n(29.7), "%"), ("top-speed", n(250.0), "mph"), ("longest-drift", n(921.0), "yd")]),
            game("gran-turismo-7", &[("wins", n(50.0), ""), ("races", n(100.0), ""), ("top-speed", n(390.0), "km/h")]),
            // a percentage alone says nothing about how many races there were
            game("forza-horizon-5", &[("win-rate", n(90.0), "%")]),
            game("dirt-rally-2", &[("wins", n(5.0), ""), ("races", n(0.0), "")]),
        ], ..Racer::default() });
        // 61 of 137, and not the average of 29.7, 50 and 90
        let s = sum(&p, "win-rate");
        assert!((s.total - 61.0 / 137.0 * 100.0).abs() < 1e-9 && s.parts.len() == 2 && s.work == "61 wins ÷ 137 races", "{s:?}");
        assert_eq!(s.left.iter().map(|l| l.title.as_str()).collect::<Vec<_>>(), ["Forza Horizon 5", "DiRT Rally 2.0"]);
        // 250 mph are more than 390 km/h
        let s = sum(&p, "top-speed");
        assert!((s.total - 402.336).abs() < 1e-9 && s.parts[0].title == "Need for Speed Heat" && s.parts[0].reading.unit == "mph");
        // only one game, so its own unit stays
        assert!((sum(&p, "longest-drift").total - 921.0).abs() < 1e-9 && sum(&p, "longest-drift").unit == "yd");
    }

    #[test]
    fn podiums_are_worked_out_only_from_all_three_places() {
        let solar = |third: Option<Value>| Racer { games: vec![game("test-drive-unlimited-solar-crown", &[("races", n(1495.0), ""), ("wins", n(1057.0), ""), ("second-places", n(229.0), ""), ("third-places", third, "")])], ..Racer::default() };
        let p = portfolio(&solar(n(76.0)));
        assert_eq!((sum(&p, "podiums").total, sum(&p, "podiums").parts[0].state, sum(&p, "podiums").parts[0].from.as_str()), (1362.0, "inferred", "1,057 first + 229 second + 76 third places"));
        assert!((sum(&p, "podium-rate").total - 91.103).abs() < 0.001 && (sum(&p, "win-rate").total - 70.702).abs() < 0.001 && p.questions.is_empty());
        let p = portfolio(&solar(None));
        assert!(!has(&p, "podiums") && !has(&p, "podium-rate"));
    }

    #[test]
    fn the_same_game_twice_counts_once() {
        let (mut pc, mut xbox) = (game("forza-horizon-5", &[("wins", n(100.0), ""), ("races", n(200.0), "")]), game("forza-horizon-5", &[("wins", n(80.0), ""), ("distance", n(50.0), "km")]));
        (pc.platform, xbox.platform, xbox.key) = ("PC".into(), "Xbox".into(), "forza-horizon-5-2".into());
        let mut r = Racer { games: vec![pc, xbox], ..Racer::default() };
        let p = portfolio(&r);
        assert_eq!((p.games, sum(&p, "wins").total, sum(&p, "wins").left.len(), sum(&p, "distance").total, p.questions.len()), (1, 100.0, 1, 50.0, 1));
        // two careers, says the person
        r.games[1].separate = true;
        let p = portfolio(&r);
        assert_eq!((p.games, sum(&p, "wins").total, p.questions.len()), (2, 180.0, 0));
        // the better one counts, whichever stands first
        r.games[1].separate = false;
        r.games.swap(0, 1);
        let p = portfolio(&r);
        assert_eq!((sum(&p, "wins").total, sum(&p, "wins").left[0].platform.as_str()), (100.0, "Xbox"));
        assert_eq!(careers(&r)[0].number("wins"), Some(100.0));
    }

    #[test]
    fn hidden_podiums_do_not_come_in_by_the_back_door() {
        let mut g = game("nfs-heat", &[("races", n(100.0), ""), ("wins", n(30.0), ""), ("second-places", n(10.0), ""), ("third-places", n(5.0), ""), ("podiums", n(45.0), "")]);
        let at = |g: &GameProfile| { let p = portfolio(&Racer { games: vec![g.clone()], ..Racer::default() }); (has(&p, "podiums"), has(&p, "podium-rate")) };
        assert_eq!(at(&g), (true, true));
        g.entries[4].hidden = true;
        assert_eq!(at(&g), (false, false));
        g.entries.pop();
        assert_eq!(at(&g), (true, true));
    }

    #[test]
    fn a_percentage_says_when_its_numbers_are_from_different_days() {
        let mut g = game("nfs-heat", &[("races", n(1000.0), ""), ("wins", n(800.0), "")]);
        for (e, day) in g.entries.iter_mut().zip(["2026-01-03 10:00", "2026-12-20 10:00"]) { let r = e.now.as_mut().unwrap(); (r.source.kind, r.taken) = (Origin::Picture, day.into()); }
        let from = |g: &GameProfile| sum(&portfolio(&Racer { games: vec![g.clone()], ..Racer::default() }), "win-rate").parts[0].from.clone();
        assert_eq!(from(&g), "800 wins of 1,000 races. Not from the same day: wins of 2026-12-20, races of 2026-01-03");
        g.entries[0].now.as_mut().unwrap().taken = "2026-12-20 11:00".into();
        assert_eq!(from(&g), "800 wins of 1,000 races");
    }

    #[test]
    fn what_is_not_certain_is_said_and_not_counted() {
        let read = |v: f64, sure: u8, checked: bool, print: &str| Reading { value: n(v), sure, checked, print: print.into(), source: Source { kind: Origin::Picture, ..Source::default() }, ..Reading::default() };
        let mut g = game("nfs-heat", &[("wins", n(40.0), "")]);
        g.entries[0].now = Some(read(40.0, 60, false, "a"));
        let mut r = Racer { games: vec![g, game("gran-turismo-7", &[("wins", n(5.0), ""), ("races", n(3.0), "")])], ..Racer::default() };
        let p = portfolio(&r);
        assert_eq!((sum(&p, "wins").total, sum(&p, "wins").left[0].title.as_str()), (5.0, "Need for Speed Heat"));
        assert_eq!(p.questions.iter().map(|q| (q.game.as_str(), q.entry.as_str())).collect::<Vec<_>>(), [("gran-turismo-7", "wins"), ("nfs-heat", "wins")]);
        // once a person has looked, it counts
        r.games[0].entries[0].now = Some(read(40.0, 60, true, "a"));
        assert_eq!(sum(&portfolio(&r), "wins").total, 45.0);
        // the same picture in two games
        r.games[1].entries[0].now = Some(read(40.0, 98, true, "a"));
        assert!(portfolio(&r).questions.iter().any(|q| q.text.contains("same picture") && q.title == "Gran Turismo 7"));
    }

    #[test]
    fn own_entries_of_earlier_versions_are_understood_by_their_name() {
        let mut g = game("nfs-heat", &[]);
        let own = |key: &str, label: &str, v: f64| Entry { key: key.into(), label: label.into(), kind: Kind::Count, now: Some(Reading { value: n(v), ..Reading::default() }), ..Entry::default() };
        g.entries = vec![own("own-1", "Number of I st place finishes", 1057.0), own("own-2", "Number of completed races", 1495.0), own("own-3", "Online races won", 3.0)];
        let p = portfolio(&Racer { games: vec![g.clone()], ..Racer::default() });
        assert_eq!((sum(&p, "wins").total, sum(&p, "races").total, p.others.len()), (1057.0, 1495.0, 1));
        // the statistic of the game goes before a look-alike
        g.entries.push(Entry { key: "wins".into(), now: Some(Reading { value: n(1100.0), ..Reading::default() }), ..Entry::default() });
        assert_eq!(sum(&portfolio(&Racer { games: vec![g], ..Racer::default() }), "wins").total, 1100.0);
    }

    #[test]
    fn a_hundred_games_are_no_effort() {
        let games: Vec<GameProfile> = registry().games.iter().map(|g| { let mut x = game(&g.id, &[]); x.entries = g.all().filter(|s| s.kind == Kind::Count).map(|s| Entry { key: s.id.clone(), now: Some(Reading { value: n(1.0), ..Reading::default() }), ..Entry::default() }).collect(); x.entries.push(Entry { key: "own-1".into(), label: "Online races won".into(), kind: Kind::Count, now: Some(Reading { value: n(1.0), ..Reading::default() }), ..Entry::default() }); x }).collect();
        let r = Racer { games, ..Racer::default() }.tidy();
        assert!(r.games.len() == registry().games.len(), "the limit is smaller than the list");
        // the names of a game's statistics are prepared the first time they are needed, and kept
        portfolio(&r);
        let start = std::time::Instant::now();
        assert_eq!(sum(&portfolio(&r), "wins").total, r.games.len() as f64);
        assert!(start.elapsed().as_millis() < 600, "{:?}", start.elapsed());
    }
}
