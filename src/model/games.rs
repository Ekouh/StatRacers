//! The game list: which statistics each game has, on which platforms, and which ways of importing exist for it.
//! One file per game in `assets/games/`, so a game is added or corrected without touching code. Everything that offers
//! a choice asks this list first, so nothing is offered that a game cannot have.
use super::value::Kind;
use crate::embedded::GAMES;
use serde::{Deserialize, Serialize};
use std::{collections::{BTreeMap, HashMap}, sync::LazyLock};

/// Kinds of games, in the order the interface lists them.
pub const CLASSES: [&str; 5] = ["Simulation", "Motorsport", "Open world", "Street and arcade", "Rally"];
pub const PLATFORMS: [&str; 5] = ["PC", "PlayStation", "Xbox", "Nintendo", "Other"];
pub const DISCIPLINES: [&str; 12] = ["GT racing", "Formula", "Endurance", "Touring cars", "Oval", "Rally", "Drifting", "Street racing", "Drag racing", "Time attack", "Karting", "Cruising"];

/// What is true about a statistic of several games together.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum How {
    /// Totals: the games are added up.
    Add,
    /// Personal bests: the best one of all games counts.
    Best,
    /// Percentages: worked out again from the totals in `Common::of`, never from the percentages.
    Rate,
    /// Belongs to its game: listed beside the others, never combined.
    #[default]
    Apart,
}

/// Which of several values of one game is the right one, when they were read on different days.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Growth {
    /// Only ever becomes more, such as wins: the highest counts.
    Up,
    /// Only ever becomes less, such as a best lap.
    Down,
    /// Goes up and down, such as money: the latest counts.
    Latest,
}

/// A statistic that means the same in many games, from `assets/statistics.json`.
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Common {
    pub id: String,
    pub name: String,
    pub kind: Kind,
    #[serde(default)]
    pub unit: String,
    /// Exactly what is counted. Values are only added up across games because this is the same for all of them.
    pub means: String,
    /// How the games are put together.
    #[serde(default)]
    pub how: How,
    /// For a rate: the two totals it is worked out from.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub of: Vec<String>,
    /// Whether it can only become more within one game. Says so where the kind of value does not.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub grows: Option<bool>,
    /// StatRacers works it out from result files. No game shows it, so nobody is asked to type it, and no picture is searched for it.
    #[serde(default, skip_serializing_if = "is_false")]
    pub made: bool,
    /// How games write it on their screens.
    #[serde(default)]
    pub say: Vec<String>,
}

fn is_false(b: &bool) -> bool { !b }

/// One statistic of one game.
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Stat {
    pub id: String,
    #[serde(default)]
    pub name: String,
    #[serde(default)]
    pub kind: Kind,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub unit: String,
    /// The only texts a grade can have, from lowest to highest.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub words: Vec<String>,
    #[serde(default, skip_serializing)]
    pub say: Vec<String>,
    /// The common statistic it is the same as, if it is.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub common: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub grows: Option<bool>,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub note: String,
    /// Only these platforms have it; empty means all of the game's.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub platforms: Vec<String>,
    /// A page that was opened names it as something this game shows. Without that it is only offered, never promised.
    #[serde(default)]
    pub checked: bool,
    /// See `Common::made`.
    #[serde(skip)]
    pub made: bool,
}

impl Stat {
    /// A statistic a person added themselves, for looking it up in pictures.
    pub fn own(id: String, name: &str, kind: Kind) -> Self { Self { id, name: name.into(), kind, unit: String::new(), words: vec![], say: vec![name.into()], common: None, grows: None, note: String::new(), platforms: vec![], checked: false, made: false } }
    fn common(id: &str) -> Self { Self { id: id.into(), name: String::new(), kind: Kind::Text, unit: String::new(), words: vec![], say: vec![], common: Some(id.into()), grows: None, note: String::new(), platforms: vec![], checked: false, made: false } }
    /// Which of several values counts.
    pub fn growth(&self) -> Growth { growth(self.kind, self.grows) }
    /// Fills in what the common statistic says.
    fn filled(mut self, common: &BTreeMap<&str, &Common>) -> Result<Self, String> {
        if let Some(c) = &self.common {
            let c = common.get(c.as_str()).ok_or(format!("there is no common statistic {c}"))?;
            if self.name.is_empty() { self.name = c.name.clone(); }
            if self.unit.is_empty() { self.unit = c.unit.clone(); }
            self.kind = c.kind;
            self.grows = self.grows.or(c.grows);
            self.say.extend(c.say.iter().cloned());
            self.made = c.made;
        }
        if self.name.is_empty() { return Err(format!("{} has no name", self.id)); }
        self.say.insert(0, self.name.clone());
        Ok(self)
    }
}

/// Counts, distances, times and records only grow; ratings, levels and money go up and down.
pub fn growth(kind: Kind, grows: Option<bool>) -> Growth {
    match (grows, kind) {
        (_, Kind::Lap) => Growth::Down,
        (Some(true), _) => Growth::Up,
        (Some(false), _) => Growth::Latest,
        (None, Kind::Count | Kind::Distance | Kind::Duration | Kind::Speed) => Growth::Up,
        _ => Growth::Latest,
    }
}

/// In the files a statistic is either the id of a common one, or written out.
#[derive(Deserialize)]
#[serde(untagged)]
enum Entry { Common(String), Own(Stat) }

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct File {
    name: String,
    #[serde(default)]
    short: String,
    #[serde(default)]
    series: String,
    year: u16,
    class: String,
    platforms: Vec<String>,
    #[serde(default)]
    steam: Option<u32>,
    #[serde(default)]
    xbox: Vec<u32>,
    statistics: Vec<Entry>,
    #[serde(default)]
    screen: String,
    #[serde(default)]
    files: Vec<String>,
    #[serde(default)]
    services: Vec<String>,
    #[serde(default)]
    limits: Vec<String>,
    #[serde(default)]
    sources: Vec<String>,
}

#[derive(Clone, Debug, Serialize)]
pub struct Game {
    pub id: String,
    pub name: String,
    /// For the narrow places on a card.
    pub short: String,
    /// The series it belongs to, such as Forza Horizon; empty for a game that stands alone. Only used to sort the list.
    pub series: String,
    pub year: u16,
    pub class: String,
    pub platforms: Vec<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub steam: Option<u32>,
    /// Its numbers at Xbox, one for each edition.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub xbox: Vec<u32>,
    pub statistics: Vec<Stat>,
    /// Where in the game the numbers stand, when that is known.
    pub screen: String,
    /// Readers for files the game leaves on a PC, by their id in `import::files`.
    pub files: Vec<String>,
    /// Online services that know this game.
    pub services: Vec<String>,
    /// What does not work, in plain words.
    pub limits: Vec<String>,
    pub sources: Vec<String>,
    /// Common statistics this game's file does not name. The person, a picture or a file can have them all the same.
    #[serde(skip)]
    pub more: Vec<Stat>,
}

pub struct Registry { pub games: Vec<Game>, pub common: Vec<Common>, /** What a game of the person's own offers: the statistics many games have. Its id is empty. */ pub own: Game, places: HashMap<String, usize> }

static REGISTRY: LazyLock<Registry> = LazyLock::new(|| load().expect("the game list is checked by the tests"));

pub fn registry() -> &'static Registry { &REGISTRY }

/// From this year on, games for the PC, PlayStation and Xbox have achievements or trophies as a rule. Older ones only where
/// their file says so, because only some of their editions have them.
const ACHIEVEMENTS: u16 = 2009;

fn load() -> Result<Registry, String> {
    let common: Vec<Common> = serde_json::from_str(include_str!("../../assets/statistics.json")).map_err(|e| format!("statistics.json: {e}"))?;
    let known: BTreeMap<&str, &Common> = common.iter().map(|c| (c.id.as_str(), c)).collect();
    let mut games = GAMES.iter().map(|(id, text)| game(id, text, &known).map_err(|e| format!("{id}.json: {e}"))).collect::<Result<Vec<_>, _>>()?;
    games.sort_by_key(|g| g.name.to_lowercase());
    let statistics = common.iter().filter(|c| !c.made).map(|c| Stat::common(&c.id).filled(&known)).collect::<Result<Vec<_>, _>>()?;
    let own = Game { id: String::new(), name: String::new(), short: String::new(), series: String::new(), year: 0, class: String::new(), platforms: PLATFORMS.map(String::from).to_vec(), steam: None, xbox: vec![], statistics, screen: String::new(), files: vec![], services: vec![], limits: vec![], sources: vec![], more: vec![] };
    let places = common.iter().enumerate().map(|(i, c)| (c.id.clone(), i)).collect();
    Ok(Registry { games, common, own, places })
}

fn game(id: &str, text: &str, common: &BTreeMap<&str, &Common>) -> Result<Game, String> {
    let f: File = serde_json::from_str(text).map_err(|e| e.to_string())?;
    let mut statistics = Vec::new();
    let mut entries = f.statistics;
    // no Nintendo console has achievements
    let kept: Vec<String> = f.platforms.iter().filter(|p| *p != "Nintendo").cloned().collect();
    if f.year >= ACHIEVEMENTS && !kept.is_empty() { entries.push(Entry::Own(Stat { platforms: if kept.len() < f.platforms.len() { kept } else { vec![] }, ..Stat::common("achievements") })); }
    // how long a game was played can be said of every game
    entries.push(Entry::Common("playtime".into()));
    for e in entries {
        let s = match e { Entry::Own(s) => s, Entry::Common(id) => Stat::common(&id) }.filled(common)?;
        if !statistics.iter().any(|o: &Stat| o.id == s.id) { statistics.push(s); }
    }
    let more = common.values().filter(|c| !statistics.iter().any(|s| s.id == c.id || s.common.as_ref() == Some(&c.id))).map(|c| Stat::common(&c.id).filled(common)).collect::<Result<_, _>>()?;
    Ok(Game { id: id.into(), more, short: if f.short.is_empty() { f.name.clone() } else { f.short }, series: f.series, name: f.name, year: f.year, class: f.class, platforms: f.platforms, steam: f.steam, xbox: f.xbox, statistics, screen: f.screen, files: f.files, services: f.services, limits: f.limits, sources: f.sources })
}

impl Registry {
    pub fn game(&self, id: &str) -> Option<&Game> { self.games.iter().find(|g| g.id == id) }
    /// The rules for a driver's game: from the list, or for a game of their own. Nothing for one only a newer version knows.
    pub fn rules(&self, id: &str) -> Option<&Game> { if id.is_empty() { Some(&self.own) } else { self.game(id) } }
    pub fn common(&self, id: &str) -> Option<&Common> { self.places.get(id).map(|i| &self.common[*i]) }
}

impl Game {
    pub fn stat(&self, id: &str) -> Option<&Stat> { self.statistics.iter().find(|s| s.id == id) }
    /// The same, with the common statistics the game's file does not name.
    pub fn any(&self, id: &str) -> Option<&Stat> { self.stat(id).or_else(|| self.more.iter().find(|s| s.id == id)) }
    /// Everything a value of this game can be.
    pub fn all(&self) -> impl Iterator<Item = &Stat> { self.statistics.iter().chain(&self.more) }
    /// Whether at least one name on its screens was checked against a source.
    pub fn is_checked(&self) -> bool { self.statistics.iter().any(|s| s.checked) }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_game_file_is_complete() {
        let r = load().unwrap();
        assert!(r.games.len() >= 90, "{}", r.games.len());
        let names: std::collections::BTreeSet<_> = r.games.iter().map(|g| g.name.to_lowercase()).collect();
        assert_eq!(names.len(), r.games.len(), "two games with the same name");
        for g in &r.games {
            assert!(CLASSES.contains(&g.class.as_str()), "{}: {}", g.id, g.class);
            assert!((1990..2030).contains(&g.year), "{}: {}", g.id, g.year);
            assert!(!g.platforms.is_empty() && g.platforms.iter().all(|p| PLATFORMS.contains(&p.as_str())), "{}", g.id);
            assert!(g.short.chars().count() <= 16, "{}: the short name is too long for a card", g.id);
            assert!(g.steam.is_none() || g.platforms.iter().any(|p| p == "PC"), "{}", g.id);
            // whoever claims to have checked something must say where
            assert!(!g.is_checked() || !g.sources.is_empty(), "{}: checked, but no source", g.id);
            for s in &g.statistics {
                assert!(s.name.chars().count() <= 40 && !s.say.iter().any(String::is_empty), "{}: {}", g.id, s.id);
                assert!(s.id.chars().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-'), "{}: {}", g.id, s.id);
                assert!(s.words.is_empty() || s.kind == Kind::Grade, "{}: {}", g.id, s.id);
                assert!(s.platforms.iter().all(|p| g.platforms.contains(p)), "{}: {}", g.id, s.id);
            }
        }
    }

    #[test]
    fn a_series_has_several_games_and_every_game_a_place_in_the_list() {
        let r = registry();
        let mut series: BTreeMap<&str, usize> = BTreeMap::new();
        for g in r.games.iter().filter(|g| !g.series.is_empty()) { *series.entry(&g.series).or_default() += 1; }
        assert!(series.values().all(|n| *n > 1), "a series of one game only hides it: {series:?}");
        assert_eq!((series["Forza Horizon"], series["Test Drive Unlimited"], series["Need for Speed"]), (6, 3, 23));
        // a game whose name begins with the name of a series belongs to it
        for g in &r.games { for s in series.keys() { assert!(!g.name.starts_with(&format!("{s} ")) || g.series == *s, "{}: {s}", g.id); } }
    }

    #[test]
    fn releases_of_one_series_stay_apart() {
        let r = registry();
        let [one, two, three] = ["test-drive-unlimited", "test-drive-unlimited-2", "test-drive-unlimited-solar-crown"].map(|g| r.game(g).unwrap());
        assert!(one.year < two.year && two.year < three.year);
        // a console game never offers what only a PC has
        assert!(r.game("gran-turismo-7").is_some_and(|g| g.files.is_empty() && g.steam.is_none()) && r.game("assetto-corsa").is_some_and(|g| !g.files.is_empty()));
        assert!(three.steam.is_some() && two.steam.is_none());
        // achievements only where the platform had them
        let of = |g: &str| r.game(g).unwrap().stat("achievements").map(|s| s.platforms.clone());
        assert_eq!((of("mario-kart-8-deluxe"), of("burnout-3"), of("gran-turismo-7")), (None, None, Some(vec![])));
    }

    #[test]
    fn a_game_of_ones_own_has_the_common_statistics() {
        let own = registry().rules("").unwrap();
        assert_eq!((own.statistics.len(), own.stat("wins").unwrap().name.as_str(), own.is_checked()), (registry().common.iter().filter(|c| !c.made).count(), "Wins", false));
        assert!(registry().rules("a game of the future").is_none() && registry().game("").is_none());
    }

    #[test]
    fn every_game_can_have_every_common_statistic_once() {
        for g in &registry().games {
            for c in &registry().common { assert!(g.all().any(|s| s.common.as_ref() == Some(&c.id)), "{}: {}", g.id, c.id); }
            let ids: std::collections::BTreeSet<_> = g.all().map(|s| &s.id).collect();
            assert_eq!(ids.len(), g.all().count(), "{}", g.id);
        }
        // the game's file does not promise it, but it can be kept
        let g = registry().game("iracing").unwrap();
        assert!(g.stat("longest-drift").is_none() && g.any("longest-drift").is_some_and(|s| s.name == "Longest drift" && s.growth() == Growth::Up));
        assert_eq!(["wins", "money", "vehicles", "level", "money-earned", "win-rate"].map(|s| g.any(s).unwrap().growth()), [Growth::Up, Growth::Latest, Growth::Latest, Growth::Latest, Growth::Up, Growth::Latest]);
    }

    #[test]
    fn drifting_can_be_kept_wherever_a_game_scores_it() {
        for id in ["carx-drift-racing-online", "carx-drift-racing-online-2"] { assert!(["drift-points", "best-drift"].iter().all(|s| registry().game(id).unwrap().stat(s).is_some()), "{id}"); }
        for id in ["assetto-corsa", "nfs-heat", "gran-turismo-7", "forza-horizon-5", ""] { assert!(registry().rules(id).unwrap().stat("best-drift").is_some(), "{id}"); }
        assert!(registry().game("iracing").unwrap().stat("best-drift").is_none());
    }

    #[test]
    fn only_things_that_add_up_are_added_up() {
        let how = |id: &str| registry().common(id).unwrap().how;
        for (id, want) in [("wins", How::Add), ("distance", How::Add), ("top-speed", How::Best), ("longest-drift", How::Best), ("win-rate", How::Rate), ("level", How::Apart), ("money", How::Apart), ("money-earned", How::Apart), ("drift-points", How::Apart), ("best-drift", How::Apart)] { assert_eq!(how(id), want, "{id}"); }
        for c in &registry().common {
            assert!(c.how != How::Add || matches!(c.kind, Kind::Count | Kind::Distance | Kind::Duration), "{}", c.id);
            // a rate is worked out from two totals that are added up themselves
            assert!(if c.how == How::Rate { c.of.len() == 2 && c.of.iter().all(|o| how(o) == How::Add) } else { c.of.is_empty() }, "{}", c.id);
        }
        // a safety rating never becomes a common statistic
        for g in &registry().games { for s in &g.statistics { assert!(!s.name.to_lowercase().contains("rating") || s.common.is_none(), "{}: {}", g.id, s.name); } }
    }
}
