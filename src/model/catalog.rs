//! The fixed lists a card chooses from. The tables are plain tab separated files in `assets/`, so they can be
//! corrected without touching code.
use serde::Serialize;

/// The nine statistics, in the order they appear on the cards.
pub const STATS: [&str; 9] = ["Braking", "Cornering", "Smoothness", "Overtaking", "Consistency", "Adaptability", "Fitness", "Feedback", "Focus"];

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
pub const MAX_LEVEL: u8 = 20;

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

/// One line of `assets/traits.txt`.
#[derive(Serialize)]
pub struct Trait { pub name: &'static str, pub text: &'static str, pub effect: &'static str, pub brief: &'static str, pub group: &'static str, pub icon: &'static str }

#[derive(Serialize)]
pub struct Country { name: &'static str, flag: &'static str }

#[derive(Serialize)]
pub struct Tracks { country: &'static str, tracks: Vec<&'static str> }

#[derive(Serialize)]
pub struct Background { name: &'static str, file: &'static str, open: bool }

#[derive(Serialize)]
pub struct Stat { name: &'static str, icon: &'static str }

/// Everything the interface needs to offer choices.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Catalog {
    traits: Vec<Trait>, trait_groups: [&'static str; 6], tracks: Vec<Tracks>, countries: Vec<Country>, backgrounds: Vec<Background>, stats: Vec<Stat>,
    limits: Limits, max_traits: usize, career_rows: usize,
}

fn pairs(table: &'static str) -> impl Iterator<Item = (&'static str, &'static str)> { table.lines().filter_map(|l| l.split_once('\t')) }

fn icon(name: &str) -> &'static str { pairs(ICONS).find(|(n, _)| *n == name).map_or("", |(_, f)| f) }

pub fn traits() -> impl Iterator<Item = Trait> {
    TRAITS.lines().filter_map(|l| {
        let mut f = l.split('\t');
        let name = f.next()?;
        Some(Trait { name, text: f.next()?, effect: f.next()?, brief: f.next()?, group: f.next()?, icon: icon(name) })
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
            stats: STATS.iter().map(|name| Stat { name, icon: icon(&format!("stat:{name}")) }).collect(),
            limits: LIMITS, max_traits: MAX_TRAITS, career_rows: CAREER_ROWS,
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
        for t in traits() { assert!(TRAIT_GROUPS.contains(&t.group) && t.brief.chars().count() <= 27, "{}", t.name); }
    }

    #[test]
    fn every_track_country_has_a_flag() {
        let c = Catalog::load();
        for t in &c.tracks { assert!(c.countries.iter().any(|f| f.name == t.country), "{}", t.country); }
    }
}
