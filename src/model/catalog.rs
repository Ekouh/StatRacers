//! The fixed lists a card chooses from. The tables are plain tab separated files in `assets/`, so they can be
//! corrected without touching code.
use serde::Serialize;

/// The nine statistics, in the order they appear on the cards, and what each one measures. From 0 to 100.
pub const STATS: [&str; 9] = ["Pace", "Qualifying", "Consistency", "Racecraft", "Overtaking", "Defending", "Cleanliness", "Adaptability", "Endurance"];
const MEANS: [&str; 9] = [
    "How fast you are over clean race laps, compared with the others in the same cars and on the same track.",
    "How fast you are over a single lap, compared with the best of qualifying.",
    "How alike your clean lap times are.",
    "What you make of a race: from where you start to where you finish.",
    "How often passing works when you try it.",
    "How often you keep your place when someone attacks.",
    "How far you drive without contact, penalties and other incidents.",
    "How well you do across different tracks, cars, kinds of racing and weather.",
    "How well your pace holds over long races and stints.",
];
/// The nine before 2.2.5, from 0 to 20, with one from before 2.2.0. Their lines in a file are kept as they are.
pub const FORMER: [&str; 10] = ["Braking", "Cornering", "Smoothness", "Overtaking", "Consistency", "Adaptability", "Drifting", "Feedback", "Focus", "Fitness"];
pub const FORMER_MAX: u8 = 20;
/// What a rating means in a word, from the lowest number it is true for.
pub const BANDS: [(u8, &str); 8] = [(90, "Exceptional"), (80, "Excellent"), (70, "Very Good"), (60, "Good"), (50, "Average"), (40, "Below Average"), (25, "Poor"), (0, "Very Poor")];

/// Trait groups offered as filters. "All" is added by the interface.
pub const TRAIT_GROUPS: [&str; 6] = ["Driving", "Race Day", "Team", "Career", "Media", "Health and Life"];

/// Name and file of each background picture. An empty name in a profile means Plain.
/// The last five are already dark in the bottom right corner, so the card adds less shadow there.
pub const BACKGROUNDS: [(&str, &str, bool); 9] = [
    ("Stripes", "stripes.png", false),
    ("Carbon", "carbon.png", false),
    ("Dots", "dots.png", false),
    ("Chevron", "chevron.png", false),
    ("Grid", "grid.png", true),
    ("Checker", "checker.png", true),
    ("Hexagon", "hexagon.png", true),
    ("Pinstripe", "pinstripe.png", true),
    ("Speed", "speed.png", true),
];

pub const MAX_TRAITS: usize = 5;
pub const CAREER_ROWS: usize = 3;
pub const CAREER_CELLS: usize = 5;
pub const MAX_LEVEL: u8 = 100;

/// Most characters that can be typed into each box, and how far pictures can be enlarged and moved.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Limits {
    name: usize, number: usize, age: usize, team: usize, biography: usize, quote: usize, career: [usize; CAREER_CELLS],
    pub zoom: [f32; 2], pan: u16, pub logo_zoom: [f32; 2], logo_pan: u16,
}

pub const LIMITS: Limits = Limits { name: 24, number: 3, age: 2, team: 28, biography: 300, quote: 150, career: [4, 18, 18, 3, 4], zoom: [1.0, 4.0], pan: 500, logo_zoom: [0.3, 3.0], logo_pan: 150 };

const TRAITS: &str = include_str!("../../assets/traits.txt");
const TRACKS: &str = include_str!("../../assets/tracks.tsv");
const FLAGS: &str = include_str!("../../assets/flags.tsv");
const ICONS: &str = include_str!("../../assets/icons.tsv");

/// One line of `assets/traits.txt`: the name, a line for the list, a few words for the card, the group. A trait only describes the driver;
/// it changes no statistic.
#[derive(Serialize)]
pub struct Trait { pub name: &'static str, pub text: &'static str, pub brief: &'static str, pub group: &'static str, pub icon: &'static str }

#[derive(Serialize)]
pub struct Country { name: &'static str, flag: &'static str }

#[derive(Serialize)]
pub struct Tracks { country: &'static str, tracks: Vec<&'static str> }

#[derive(Serialize)]
pub struct Background { name: &'static str, file: &'static str, open: bool }

#[derive(Serialize)]
pub struct Stat { name: &'static str, icon: &'static str, means: &'static str }

/// Everything the interface needs to offer choices.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Catalog {
    traits: Vec<Trait>, trait_groups: [&'static str; 6], tracks: Vec<Tracks>, countries: Vec<Country>, backgrounds: Vec<Background>, stats: Vec<Stat>,
    limits: Limits, max_traits: usize, career_rows: usize, max_level: u8, bands: [(u8, &'static str); 8],
}

fn pairs(table: &'static str) -> impl Iterator<Item = (&'static str, &'static str)> { table.lines().filter_map(|l| l.split_once('\t')) }

fn icon(name: &str) -> &'static str { pairs(ICONS).find(|(n, _)| *n == name).map_or("", |(_, f)| f) }

pub fn traits() -> impl Iterator<Item = Trait> {
    TRAITS.lines().filter_map(|l| {
        let mut f = l.split('\t');
        let name = f.next()?;
        Some(Trait { name, text: f.next()?, brief: f.next()?, group: f.next()?, icon: icon(name) })
    })
}

pub fn is_trait(name: &str) -> bool { TRAITS.lines().any(|l| l.split('\t').next() == Some(name)) }

pub fn is_background(name: &str) -> bool { name.is_empty() || BACKGROUNDS.iter().any(|b| b.0 == name) }

impl Catalog {
    pub fn load() -> Self {
        Self {
            traits: traits().collect(),
            trait_groups: TRAIT_GROUPS,
            tracks: pairs(TRACKS).map(|(country, t)| Tracks { country, tracks: t.split(';').collect() }).collect(),
            countries: pairs(FLAGS).map(|(name, flag)| Country { name, flag }).collect(),
            backgrounds: BACKGROUNDS.map(|(name, file, open)| Background { name, file, open }).into(),
            stats: STATS.iter().zip(MEANS).map(|(name, means)| Stat { name, icon: icon(&format!("stat:{name}")), means }).collect(),
            limits: LIMITS, max_traits: MAX_TRAITS, career_rows: CAREER_ROWS, max_level: MAX_LEVEL, bands: BANDS,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_list_is_complete_and_points_at_real_files() {
        let c = Catalog::load();
        assert_eq!((c.traits.len(), c.countries.len(), c.tracks.len(), c.backgrounds.len(), c.stats.len()), (126, 252, 25, 9, 9));
        let assets = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("assets");
        for f in c.traits.iter().map(|t| t.icon).chain(c.stats.iter().map(|s| s.icon)) { assert!(!f.is_empty() && assets.join("icons").join(f).is_file(), "{f}"); }
        for f in &c.countries { assert!(assets.join("flags").join(f.flag).is_file(), "{}", f.name); }
        for b in &c.backgrounds { assert!(assets.join("backgrounds").join(b.file).is_file(), "{}", b.name); }
    }

    #[test]
    fn traits_have_a_known_group_and_a_short_description() {
        for t in traits() { assert!(TRAIT_GROUPS.contains(&t.group) && !t.brief.is_empty() && t.brief.chars().count() <= 27, "{}", t.name); }
    }

    /// Traits change nothing, so no line may promise an effect such as "Overtaking +2" or name a statistic that is gone.
    #[test]
    fn traits_say_something_of_their_own_and_promise_nothing() {
        let (mut texts, mut briefs, mut names) = (std::collections::HashSet::new(), std::collections::HashSet::new(), std::collections::HashSet::new());
        for line in TRAITS.lines() { assert_eq!(line.split('\t').count(), 4, "{line}"); }
        for t in traits() {
            assert!(names.insert(t.name) && texts.insert(t.text) && briefs.insert(t.brief), "twice: {}", t.name);
            assert!((40..=105).contains(&t.text.chars().count()) && t.text.ends_with(['.', '!', '?']), "{}: {}", t.name, t.text);
            for s in [t.text, t.brief] {
                assert!(!s.contains(['+', '%', '$']) && !s.split(' ').any(|w| w.len() > 1 && w.starts_with('-')), "{s}");
                for gone in ["Driver Stats", "Marketability", "Improvability", "Smoothness", "Mechanic Relationship", "Desired Earnings", "Modifier"] { assert!(!s.contains(gone), "{s}"); }
            }
        }
    }

    #[test]
    fn every_track_country_has_a_flag() {
        let c = Catalog::load();
        for t in &c.tracks { assert!(c.countries.iter().any(|f| f.name == t.country), "{}", t.country); }
    }
}
