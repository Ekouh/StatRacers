//! Normalization: which statistic a name from outside means. "Number of I st place finishes", "Races won" and "1ST PLACE
//! FINISHES" are all Wins. The same rules hold for pictures, tables and what an AI answers.
//!
//! A name only means a statistic when all of it is explained. "Distance traveled with favorite car" is a part of the distance
//! and never the distance, so whatever is left over makes it something else. What the person corrected once is known from then on.
use super::{games::Stat, value::{convert, parse, plain, Kind, Parsed, Value}};
use serde::{Deserialize, Serialize};
use std::{collections::{BTreeMap, HashMap, HashSet}, sync::LazyLock};

/// Words that change nothing about what is counted. "Wins A" is about cars of class A, so "a" only counts as one in front.
const EMPTY: [&str; 17] = ["of", "the", "an", "your", "my", "number", "no", "nr", "num", "qty", "total", "overall", "lifetime", "amount", "count", "alltime", "ever"];
/// Those of them that can be left out of a name the person has explained. "Total races" and "Races" can be two things in one game.
const FILLER: [&str; 9] = ["of", "the", "your", "my", "number", "no", "nr", "num", "qty"];
/// Other ways of writing the same word.
const SAME: [(&str, &str); 33] = [("travelled", "traveled"), ("favourite", "favorite"), ("fav", "favorite"), ("kilometers", "km"), ("kilometres", "km"), ("kilometer", "km"), ("miles", "mi"), ("percentage", "percent"), ("%", "percent"), ("pct", "percent"), ("ratio", "percent"), ("rate", "percent"),
    ("vehicle", "car"), ("vehicles", "cars"), ("automobiles", "cars"), ("autos", "cars"), ("victory", "win"), ("victories", "wins"), ("first", "1st"), ("second", "2nd"), ("third", "3rd"), ("three", "3"), ("maximum", "max"), ("average", "avg"), ("finishes", "finish"), ("finished", "finish"), ("places", "place"),
    ("champion", "championship"), ("colour", "color"), ("metres", "meters"), ("licence", "license"), ("make", "brand"), ("manufacturer", "brand")];
/// Words that say: only some of it. They are never dropped, so such a name matches no total; this list is for telling the person why.
const PART: [&str; 48] = ["with", "from", "in", "by", "per", "during", "using", "against", "vs", "today", "daily", "week", "weekly", "month", "monthly", "season", "seasonal", "session", "last", "latest", "current", "recent", "this", "online", "multiplayer", "ranked", "solo", "co-op", "coop", "crew", "club", "event",
    "challenge", "challenges", "playlist", "street", "rally", "police", "lost", "left", "remaining", "failed", "abandoned", "streak", "needed", "next", "class", "offline"];
/// The same for the headings over a list.
const NARROW: [&str; 30] = ["online", "multiplayer", "ranked", "season", "seasonal", "today", "daily", "week", "weekly", "month", "monthly", "session", "last", "latest", "recent", "solo", "co-op", "coop", "crew", "club", "event", "offline", "drag", "drift", "circuit", "sprint", "rivals", "league", "trial", "trials"];
/// Words that can stand beside those in a heading. Headings that stand side by side have no others, or they are something else.
const MODE: [&str; 13] = ["this", "mode", "stats", "statistics", "races", "race", "racing", "play", "only", "time", "sport", "events", "battle"];

/// 1st, 2nd and 3rd as readers see them. "I st" is what is left of "1st" in many typefaces.
fn ordinal(w: &str) -> Option<&'static str> { match w.to_lowercase().as_str() { "1st" | "lst" | "ist" | "|st" | "!st" => Some("1st"), "2nd" | "znd" => Some("2nd"), "3rd" | "3ro" => Some("3rd"), _ => None } }

/// Puts "I st" and "2 nd" together again.
fn mended(mut w: Vec<String>) -> Vec<String> {
    let mut i = 0;
    while i + 1 < w.len() { if let Some(o) = ordinal(&format!("{}{}", w[i], w[i + 1])).filter(|_| matches!(w[i + 1].to_lowercase().as_str(), "st" | "nd" | "rd")) { w[i] = o.into(); w.remove(i + 1); } i += 1; }
    w
}

/// Whether two words belong to a place such as 1st, so that the 1 is no value.
pub fn is_ordinal(w: &str, next: Option<&str>) -> bool { ordinal(w).is_some() || next.is_some_and(|n| matches!(n, "st" | "nd" | "rd") && ordinal(&format!("{w}{n}")).is_some()) }

/// The name as a person would write it, for a value that keeps its own name.
pub fn readable(label: &str) -> String { mended(label.split_whitespace().map(String::from).collect()).iter().map(|w| ordinal(w).filter(|_| w.len() == 3).map_or(w.clone(), String::from)).collect::<Vec<_>>().join(" ") }

/// `SAME`, also for words with letters that readers mix up.
static SPELLINGS: LazyLock<HashMap<String, &str>> = LazyLock::new(|| SAME.iter().map(|s| (if s.0 == "%" { "%".into() } else { alike(s.0) }, s.1)).collect());

static EMPTY_READ: LazyLock<HashSet<String>> = LazyLock::new(|| EMPTY.iter().map(|w| alike(w)).collect());

/// The words as they stand there, only without capitals and signs.
fn raw(label: &str) -> Vec<String> {
    mended(label.to_lowercase().replace('%', " % ").replace("all-time", "alltime").replace("all time", "alltime").split(|c: char| c.is_whitespace() || "/-_:&+,".contains(c)).map(|w| w.trim_matches(|c: char| !c.is_alphanumeric() && c != '%' && c != '|').to_string()).filter(|w| !w.is_empty()).collect())
}

/// The words that count, in one spelling.
fn words(raw: &[String]) -> Vec<String> {
    let mut out: Vec<String> = raw.iter().map(|w| ordinal(w).map(String::from).or_else(|| SPELLINGS.get(&if w == "%" { "%".into() } else { alike(w) }).map(|s| (*s).into())).unwrap_or_else(|| w.clone())).collect();
    let empty = |w: &String| EMPTY_READ.contains(&alike(w));
    if out.len() > 1 && out[0] == "a" { out.remove(0); }
    if !out.iter().all(empty) { out.retain(|w| !empty(w)); }
    // "Race count" is a number of races
    if out.len() == 1 && raw.len() > 1 && !out[0].ends_with('s') && raw.iter().any(|w| matches!(w.as_str(), "count" | "number" | "no" | "nr" | "num" | "qty")) { out[0].push('s'); }
    // "RACE" on a button is not "Races": one word alone keeps its ending
    if out.len() > 1 { for w in &mut out { if w.len() > 3 && w.ends_with('s') && !w.ends_with("ss") { w.pop(); } } }
    out
}

/// A name taken apart, ready for comparing.
struct Said { words: Vec<String>, sorted: Vec<String>, /** All letters in a row. */ flat: Vec<char>, /** Words with digits, such as 1st. */ digits: Vec<String>, /** It speaks of several: "Races won", "Number of wins". */ many: bool, /** One of the words is a plural. */ plural: bool, ends_plural: bool }

impl Said {
    fn new(label: &str) -> Self {
        let raw = raw(label);
        let words = words(&raw);
        let plural = |w: &String| { let a = alike(w); a.chars().count() > 3 && a.ends_with('s') && !a.ends_with("ss") };
        let read: Vec<String> = words.iter().map(|w| alike(w)).collect();
        let flat = alike(&words.concat()).chars().collect();
        let any = raw.iter().any(plural);
        let mut sorted = read;
        sorted.sort_unstable();
        Self { digits: words.iter().filter(|w| w.chars().any(|c| c.is_ascii_digit())).cloned().collect(), many: any || raw.iter().any(|w| EMPTY_READ.contains(&alike(w)) && !matches!(w.as_str(), "of" | "the" | "an" | "your" | "my")), plural: any, ends_plural: raw.last().is_some_and(plural), words, sorted, flat }
    }
}

/// Signs that readers mix up count as the same in names.
fn alike(s: &str) -> String { plain(s).chars().map(|c| match c { '0' => 'o', '1' | 'i' | '|' => 'l', '5' => 's', '8' => 'b', c => c }).collect::<String>().replace("rn", "m").replace("vv", "w") }
fn twins(a: char, b: char) -> bool { ["ceo", "uv", "nh", "mn", "tf", "gq", "ao"].iter().any(|g| g.contains(a) && g.contains(b)) }

/// How many letters were read wrongly, or nothing when they are different names. Only letters that readers mix up may differ:
/// "Stars" is no wrongly read "Races", and "Longest draft" is no "Longest drift". Numbers in names, such as 1st and 2nd, have
/// to be the same. In short names one letter says so much that it counts double.
fn off(a: &Said, b: &Said, ordered: bool) -> Option<usize> {
    if a.words.is_empty() || b.words.is_empty() || a.digits != b.digits { return None; }
    // "completed races" and "races completed"
    if !ordered && a.words.len() > 1 && a.sorted == b.sorted { return Some(0); }
    let n = b.flat.len();
    if a.flat.len() != n { return None; }
    let most = if n < 4 { 0 } else { (n / 6).clamp(1, 2) };
    let mut wrong = 0;
    for (x, y) in a.flat.iter().zip(&b.flat).filter(|(x, y)| x != y) { wrong += 1; if wrong > most || !twins(*x, *y) { return None; } }
    Some(if n < 10 { wrong * 2 } else { wrong })
}

/// The unit a name says, as in "Miles driven" or "Top speed (mph)".
fn unit_in(label: &str) -> Option<&'static str> {
    let bracket = label.contains(['(', '[']);
    label.to_lowercase().split(|c: char| !c.is_alphanumeric() && c != '/').find_map(|w| Some(match w { "miles" | "mile" | "mi" => "mi", "km" | "kms" | "kilometers" | "kilometres" => "km", "meters" | "metres" => "m", "m" if bracket => "m", "feet" | "ft" => "ft", "yards" | "yds" | "yd" => "yd", "mph" => "mph", "km/h" | "kmh" | "kph" => "km/h", "hours" | "hrs" => "h", "h" if bracket => "h", "minutes" | "mins" | "min" => "min", "seconds" | "secs" | "sec" => "s", _ => return None }))
}

/// "Top speed (km/h)" without the unit in brackets.
fn unitless(label: &str) -> &str { match label.trim_end().strip_suffix([')', ']']).and_then(|l| l.rsplit_once(['(', '['])) { Some((name, unit)) if !name.trim().is_empty() && unit_in(&format!("({unit})")).is_some() && unit.split_whitespace().count() <= 2 => name.trim_end(), _ => label } }

/// Reads a value as this statistic. A number without a unit has the one its name says, else the usual one: "Miles driven 24,816"
/// are miles, although distances are kilometers otherwise.
pub fn value_of(s: &Stat, label: &str, text: &str) -> Option<Parsed> {
    let said = unit_in(label);
    if let Some(u) = said.filter(|_| s.kind == Kind::Duration && !text.contains(|c: char| c.is_alphabetic() || c == ':')) { if let Some(p) = parse(s.kind, &format!("{} {u}", text.trim()), &s.unit, &s.words) { return Some(p); } }
    let unit = said.filter(|u| matches!(s.kind, Kind::Distance | Kind::Speed) && convert(1.0, u, &s.unit).is_some()).unwrap_or(&s.unit);
    let p = parse(s.kind, text, unit, &s.words)?;
    // a ratio of 0.42 are 42 percent
    match (s.kind, p.value.number()) { (Kind::Percent, Some(n)) if n > 0.0 && n <= 1.0 && !text.contains('%') && label.to_lowercase().contains("ratio") => Some(Parsed { value: Value::Number((n * 1000.0).round() / 10.0), exact: false, ..p }), _ => Some(p) }
}

/// The form in which a corrected name is remembered: the same however it is written or read next time.
pub fn key(label: &str) -> String {
    let raw = raw(label);
    let filler = |w: &&String| FILLER.contains(&w.as_str());
    let all = raw.iter().all(|w| filler(&w));
    // a digit that stands alone is one, as in "Class 5"
    raw.iter().filter(|w| all || !filler(w)).map(|w| if w.len() == 1 { w.clone() } else { ordinal(w).map_or_else(|| alike(w), String::from) }).collect::<Vec<_>>().join(" ")
}

/// A name the person has explained: as it was written, and the statistic it means, or nothing for "none of them".
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Lesson { pub said: String, pub stat: Option<String> }

/// What the names of one game mean, by `key` of the name.
pub type Learned = BTreeMap<String, Lesson>;

/// What a name means.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Match { /** Its place in the list of statistics. */ pub stat: usize, /** Letters that differ. */ pub off: usize, /** The person said so earlier. */ pub learned: bool, /** It says "career", which is also the name of a mode in many games. */ pub career: bool, /** "Race completed" and not "Races completed": perhaps a reward for one. */ pub single: bool }

impl Match {
    /// How certain it is that the name means this, from 0 to 100.
    pub fn sure(&self) -> u8 { match (self.career || self.single, self.off) { (true, _) => 70, (_, 0) => 98, (_, 1) => 88, _ => 75 } }
    /// What the person should know about it.
    pub fn note(&self) -> &'static str { if self.career { "Career can also mean only the career mode of the game." } else if self.single { "It speaks of one, so it may be a reward or an event and no total. Please compare." } else if self.learned { "You chose this for the same name earlier." } else { "" } }
}

/// The names of all statistics a game can have, ready for comparing.
pub struct Names<'a> { pub stats: &'a [Stat], says: Vec<(usize, &'a str, Said)>, learned: &'a Learned }

impl<'a> Names<'a> {
    pub fn new(stats: &'a [Stat], learned: &'a Learned) -> Self {
        let says = stats.iter().enumerate().filter(|(_, s)| !s.made).flat_map(|(i, s)| s.say.iter().map(move |t| { let mut said = Said::new(t); said.many |= ordinal(t).is_some(); (i, t.as_str(), said) })).collect();
        Self { stats, says, learned }
    }

    /// The statistic this name means. `typed` is for names that came as text and not from a picture: those have no wrong letters.
    pub fn of(&self, label: &str, typed: bool) -> Option<Match> {
        match self.learned.get(&key(label)).map(|l| &l.stat) {
            Some(None) => return None,
            Some(Some(id)) => if let Some(stat) = self.stats.iter().position(|s| s.id == *id) { return Some(Match { stat, learned: true, ..Match::default() }); },
            None => {}
        }
        let label = unitless(label);
        // "Races / Wins" are two statistics and not "race wins"
        let parts: Vec<&str> = label.split(['/', '&', ',', '+']).filter(|p| p.contains(char::is_alphanumeric)).collect();
        let joined = parts.len() > 1;
        if joined { let mut all = parts.iter().filter_map(|p| self.nearest(p, typed, true)).map(|m| m.stat); if let Some(a) = all.next() { if all.any(|b| b != a) { return None; } } }
        self.nearest(label, typed, joined).or_else(|| {
            let low = label.to_lowercase();
            let rest: Vec<&str> = low.split_whitespace().filter(|w| *w != "career").collect();
            if rest.is_empty() || rest.len() == low.split_whitespace().count() { return None; }
            self.nearest(&rest.join(" "), typed, joined).map(|m| Match { career: true, ..m })
        })
    }

    /// `ordered`: the words have to stand in the same order.
    fn nearest(&self, label: &str, typed: bool, ordered: bool) -> Option<Match> {
        let mut best: Option<Match> = None;
        let want = Said::new(label);
        for (stat, say, said) in &self.says {
            // two letters such as SR are only a name when written exactly so
            let d = if plain(say).chars().count() <= 3 { (label.trim_end_matches([':', '.']) == *say || (typed && plain(label) == plain(say))).then_some(0) } else { off(&want, said, ordered) };
            let Some(off) = d.filter(|d| !typed || *d == 0) else { continue };
            let kind = self.stats[*stat].kind;
            // "Speed records" says how many there are, and not how fast
            if want.ends_plural && !said.plural && !matches!(kind, Kind::Text | Kind::Grade) { continue; }
            let single = kind == Kind::Count && said.many && !want.many;
            // the fastest lap is a time, and fastest laps are a number of them
            if single && want.words.iter().any(|w| w == "lap") { continue; }
            if best.is_none_or(|b| (off, single) < (b.off, b.single)) { best = Some(Match { stat: *stat, off, single, ..Match::default() }); }
        }
        best
    }

    /// How many words a name can have for a text that follows directly, as in "Favorite car Porsche 911".
    pub fn lengths(&self) -> impl Iterator<Item = (usize, usize)> + '_ { self.says.iter().map(|(stat, say, _)| (*stat, say.split_whitespace().count())) }

    /// The statistic this name is only a part of, for telling the person why it is kept apart.
    pub fn part_of(&self, label: &str) -> Option<&'a Stat> {
        let have = words(&raw(label));
        if !label.to_lowercase().split_whitespace().any(|w| PART.contains(&w)) { return None; }
        let known = |have: &[String]| self.says.iter().filter(|(i, _, s)| self.stats[*i].common.is_some() && plain(self.says_of(*i)).chars().count() > 3 && !s.words.is_empty() && s.words.len() < have.len().max(2) && s.words.iter().all(|x| have.iter().any(|h| h == x || h.strip_suffix('s') == Some(x) || x.strip_suffix('s') == Some(h)))).max_by_key(|(_, _, s)| (s.words.len(), std::cmp::Reverse(have.iter().position(|h| s.words.contains(h))))).map(|(i, ..)| &self.stats[*i]);
        // "Wins with favorite car" is about the wins
        let before = have.iter().position(|h| PART.contains(&h.as_str())).unwrap_or(0);
        Some(&have[..before]).filter(|h| !h.is_empty()).and_then(known).or_else(|| known(&have))
    }
    fn says_of(&self, stat: usize) -> &str { &self.stats[stat].name }
}

/// Whether a heading says that everything under it is only a part, such as ONLINE or THIS SEASON. DRIFT over "Longest drift" says nothing new.
pub fn narrows(heading: &str, name: &str) -> bool {
    let low = heading.to_lowercase();
    low.contains("sport mode") || low.split(|c: char| !c.is_alphanumeric() && c != '-').any(|w| NARROW.contains(&w) && !plain(name).contains(&plain(w)))
}
/// Whether a heading names a part of the game and nothing else.
pub fn is_mode(heading: &str) -> bool { let low = heading.to_lowercase(); let mut w = low.split_whitespace().peekable(); w.peek().is_some() && w.all(|w| NARROW.contains(&w) || MODE.contains(&w)) }

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::games::registry;

    fn stats(game: &str) -> Vec<Stat> { registry().rules(game).unwrap().all().cloned().collect() }
    fn means(game: &str, label: &str) -> Option<String> { let (s, l) = (stats(game), Learned::new()); let n = Names::new(&s, &l); n.of(label, false).map(|m| s[m.stat].id.clone()) }

    #[test]
    fn the_same_statistic_under_every_name() {
        for (id, names) in [
            ("races", &["Total Races", "Number of completed races", "RACES COMPLETED", "Races Entered", "Races finished", "No. of races", "Lifetime races", "Races:", "Races driven", "Race starts"][..]),
            ("wins", &["Race Wins", "Races Won", "Number of 1st Place Finishes", "Number of I st place finishes", "Number of lst place finishes", "First Place Finishes", "Victories", "Total number of wins", "RACE VICTORIES", "1st places", "Wlns"]),
            ("second-places", &["Number of 2nd place finishes", "Second place finishes", "2 nd places"]),
            ("third-places", &["Number of 3rd place finishes", "Third places"]),
            ("podiums", &["Podium finishes", "Total podiums", "Top 3 finishes", "Top three finishes"]),
            ("distance", &["Distance traveled", "Total distance travelled", "Distance Driven", "Kilometres driven", "Total Miles Driven"]),
            ("win-rate", &["Win percentage", "Win %", "Wins %", "Race win %", "Win rate", "Win ratio"]),
            ("vehicles", &["Number of cars", "Cars owned", "Vehicles owned", "Total vehicles"]),
            ("playtime", &["Play time", "Time played", "Total time played", "Playtime"]),
            ("favourite-car", &["Favorite car", "Favourite vehicle"]),
            ("money-earned", &["Total money earned", "Total money eamed", "Credits earned"]),
            ("drift-distance", &["Total drift distance"]), ("longest-drift", &["Longest drift"]), ("longest-jump", &["Longest jump"]), ("top-speed", &["Top speed", "Maximum speed", "TOP SPEED"]),
        ] { for n in names { assert_eq!(means("", n).as_deref(), Some(id), "{n}"); } }
    }

    #[test]
    fn a_part_is_never_the_whole() {
        for n in ["Distance traveled with favorite car", "Races lost", "Wins with favorite car", "Total money spent", "Online races won", "Win streak", "Races this week", "Total jump distance", "Instant Challenge win percentage", "Number of Instant Challenges won", "Daily races", "Number of 4th place finishes",
            "Races left", "Laps led", "Best win streak", "Total money earned from Instant Challenges", "Race", "Completed", "Won", "Time", "Total", "Number of districts visited", "Favorite radio station", "Wins needed", "Place", "Drift events won", "Average speed", "Levels"] { assert_eq!(means("", n), None, "{n}"); }
        let (s, l) = (stats(""), Learned::new());
        let part = |n: &str| Names::new(&s, &l).part_of(n).map(|s| s.id.as_str());
        assert_eq!((part("Distance traveled with favorite car"), part("Online races won"), part("Tickets used"), part("Total distance")), (Some("distance"), Some("wins"), None, None));
        for (h, n) in [("ONLINE", true), ("THIS SEASON", true), ("Last race", true), ("SPORT MODE", true), ("Drag races", true), ("RACE STATISTICS", false), ("GENERAL", false), ("Career", false)] { assert_eq!(narrows(h, "Wins"), n, "{h}"); }
        assert!(!narrows("DRIFT", "Longest drift") && narrows("DRIFT", "Races won") && is_mode("Online stats") && !is_mode("Online rank"));
    }

    #[test]
    fn places_and_games_are_not_mixed_up() {
        // one sign apart, and three different statistics
        assert_eq!(["1st place finishes", "2nd place finishes", "3rd place finishes"].map(|n| means("nfs-heat", n).unwrap()), ["wins", "second-places", "third-places"]);
        // a name only this game has goes before the common ones; another game does not know it
        assert_eq!((means("nfs-heat", "Times busted").as_deref(), means("gran-turismo-7", "Times busted")), (Some("times-busted"), None));
        assert_eq!(means("test-drive-unlimited-solar-crown", "Number of Instant Challenges completed").as_deref(), Some("challenges"));
        assert_eq!((means("assetto-corsa-competizione", "SA").as_deref(), means("assetto-corsa-competizione", "sa")), (Some("safety"), None));
    }

    #[test]
    fn certainty_falls_with_every_doubt() {
        let (s, l) = (stats(""), Learned::new());
        let sure = |n: &str| Names::new(&s, &l).of(n, false).map(|m| m.sure());
        assert_eq!((sure("Races won"), sure("Podium finlshes"), sure("Podiun finishes"), sure("Distanoe travelcd"), sure("Career wins")), (Some(98), Some(98), Some(88), Some(75), Some(70)));
        // what was typed has no wrong letters
        assert!(Names::new(&s, &l).of("Podiun finishes", true).is_none() && Names::new(&s, &l).of("races_won", true).is_some());
    }

    #[test]
    fn what_was_corrected_once_is_known() {
        let s = stats("nfs-heat");
        let learned: Learned = [("Events crushed", Some("wins")), ("Total races", None), ("Old thing", Some("gone"))].map(|(said, stat)| (key(said), Lesson { said: said.into(), stat: stat.map(String::from) })).into();
        let n = Names::new(&s, &learned);
        let id = |t: &str| n.of(t, false).map(|m| (s[m.stat].id.as_str(), m.learned));
        // also when it is written or read a little differently next time
        assert_eq!((id("Events crushed"), id("EVENTS CRU5HED"), id("Number of events crushed:")), (Some(("wins", true)), Some(("wins", true)), Some(("wins", true))));
        // "none of these" is remembered too; a statistic that no longer exists does no harm
        assert_eq!((id("Total races"), id("Old thing"), id("Races won")), (None, None, Some(("wins", false))));
    }

    #[test]
    fn names_of_ones_own_stay_readable() { for (a, b) in [("Number of I st place finishes", "Number of 1st place finishes"), ("Cars  owned", "Cars owned"), ("ISTANBUL Park", "ISTANBUL Park"), ("Number of 2 nd gear shifts", "Number of 2nd gear shifts")] { assert_eq!(readable(a), b); } }

    #[test]
    fn words_that_only_look_similar_are_other_words() {
        for n in ["Stars", "Total Stars", "Race stars", "STATS", "Race Stats", "START", "Races placed", "Races uncompleted", "Races completed GT", "TITLE", "Tiles", "CHAMPIONSHIP", "Champion", "PODIUM", "Cards collected", "Caps collected", "Maps collected", "Warnings", "Learnings", "Map completed", "Cups completed", "Draft distance", "Longest draft", "Best draft",
            "Distance driven in", "Distance driven EV", "Clear laps", "Clan races", "Aces won", "W/L Ratio", "Wins A", "Race wins A", "Race wins B", "Races/Wins", "Races & Wins", "Races, wins", "Wins / Races", "Laps/Clean", "Speed records", "Drift records", "Fastest lap", "FASTEST LAP"] { assert_eq!(means("forza-horizon-5", n), None, "{n}"); }
        assert_eq!((means("the-crew-2", "Stats"), means("test-drive-unlimited-solar-crown", "Clan races")), (None, None));
        // one race, one podium: perhaps a reward
        let (s, l) = (stats(""), Learned::new());
        let sure = |n: &str| Names::new(&s, &l).of(n, false).map(|m| (s[m.stat].id.as_str(), m.sure()));
        for (n, id) in [("Race completed", "races"), ("Clean race", "clean-races"), ("Pole position", "poles"), ("Podium finish", "podiums"), ("1st place", "wins"), ("1st", "wins")] { assert_eq!(sure(n), Some((id, 70)), "{n}"); }
        for (n, id) in [("Pole positions", "poles"), ("Fastest laps", "fastest-laps"), ("1st places", "wins"), ("Car collection", "vehicles"), ("Race count", "races"), ("Podium count", "podiums"), ("Total miles", "distance"), ("Top speed (km/h)", "top-speed"), ("Distance driven (km)", "distance"), ("Playtime (hours)", "playtime")] { assert_eq!(sure(n), Some((id, 98)), "{n}"); }
        assert_eq!(Names::new(&s, &l).part_of("Wins with favorite car").map(|s| s.id.as_str()), Some("wins"));
    }

    #[test]
    fn a_unit_in_the_name_counts() {
        let s = stats("");
        let read = |id: &str, name: &str, text: &str| value_of(s.iter().find(|s| s.id == id).unwrap(), name, text).map(|p| (p.value.number().unwrap(), p.unit));
        assert_eq!(read("distance", "Total Miles Driven", "24,816"), Some((24816.0, "mi".into())));
        assert_eq!(read("distance", "Total Miles Driven", "24,816 km"), Some((24816.0, "km".into())));
        assert_eq!(read("distance", "Total distance", "24,816"), Some((24816.0, "km".into())));
        assert_eq!(read("top-speed", "Top speed (mph)", "212"), Some((212.0, "mph".into())));
        assert_eq!((read("playtime", "Minutes played", "90"), read("playtime", "Playtime", "90")), (Some((5400.0, String::new())), Some((324_000.0, String::new()))));
        assert_eq!((read("win-rate", "Win ratio", "0.42"), read("win-rate", "Win rate", "0.42 %")), (Some((42.0, "%".into())), Some((0.42, "%".into()))));
    }

    #[test]
    fn a_lesson_is_only_about_that_name() {
        let s = stats("nfs-heat");
        let learned: Learned = [("Total races", None), ("Overall wins", Some("times-busted")), ("Races Class S", None)].map(|(said, stat)| (key(said), Lesson { said: said.into(), stat: stat.map(String::from) })).into();
        let n = Names::new(&s, &learned);
        let id = |t: &str| n.of(t, false).map(|m| s[m.stat].id.as_str());
        assert_eq!((id("Races"), id("Lifetime races"), id("TOTAL RACES"), id("Wins"), id("Overall wins")), (Some("races"), Some("races"), None, Some("wins"), Some("times-busted")));
        assert_ne!(key("Races Class S"), key("Races Class 5"));
    }
}
