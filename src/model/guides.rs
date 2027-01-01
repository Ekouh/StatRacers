//! Where a game shows its numbers and how a picture of them is taken, from `assets/guides.json`. A menu is only described when
//! a page that was opened describes it; for every other game there are general words that do not pretend to know it.
use super::games::registry;
use serde::{Deserialize, Serialize};
use std::{collections::BTreeMap, sync::LazyLock};

#[derive(Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Guides {
    /// For games whose menus nobody has checked, and for games of the person's own.
    pub general: Vec<String>,
    /// What makes a picture easy to read.
    pub readable: Vec<String>,
    /// How to take a picture, by platform.
    pub platforms: BTreeMap<String, Capture>,
    /// Where the numbers are, by the id of the game.
    pub games: BTreeMap<String, Guide>,
}

#[derive(Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Capture {
    pub take: Vec<String>,
    /// How the picture gets to this PC.
    pub bring: Vec<String>,
    #[serde(skip_serializing)]
    pub sources: Vec<String>,
}

#[derive(Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Guide {
    #[serde(rename = "where")]
    pub places: Vec<String>,
    /// The pages that say so.
    #[serde(skip_serializing)]
    pub sources: Vec<String>,
}

static GUIDES: LazyLock<Guides> = LazyLock::new(|| {
    let mut g = read().expect("the guides are checked by the tests");
    // some files of the game list know the place already
    for x in registry().games.iter().filter(|x| !x.screen.is_empty()) {
        g.games.entry(x.id.clone()).or_insert_with(|| Guide { places: vec![x.screen.clone()], sources: x.sources.clone() });
    }
    g
});

fn read() -> Result<Guides, serde_json::Error> { serde_json::from_str(include_str!("../../assets/guides.json")) }

pub fn guides() -> &'static Guides { &GUIDES }

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::games::PLATFORMS;

    fn page(s: &str) -> bool { s.starts_with("https://") && !s.contains(' ') }

    #[test]
    fn every_guide_belongs_to_a_game_and_says_who_says_so() {
        for (id, g) in &guides().games {
            assert!(registry().game(id).is_some(), "{id} is in no list");
            assert!(!g.places.is_empty(), "{id}");
            assert!(!g.sources.is_empty() && g.sources.iter().all(|s| page(s) || s.starts_with("Screenshots of the game's own ")), "{id}: {:?}", g.sources);
        }
        // what the game files know is not lost, and nothing is made up for a game that was not checked
        assert!(["nfs-most-wanted-2005", "burnout-paradise", "iracing", "test-drive-unlimited-solar-crown"].iter().all(|id| guides().games.contains_key(*id)));
        assert!(["nfs-heat", "wreckfest", "mario-kart-8-deluxe", "forza-horizon-5"].iter().all(|id| !guides().games.contains_key(*id)));
    }

    #[test]
    fn every_platform_says_how_to_take_a_picture() {
        assert_eq!(guides().platforms.keys().map(String::as_str).collect::<std::collections::BTreeSet<_>>(), PLATFORMS.into());
        for (name, c) in &guides().platforms {
            assert!(!c.take.is_empty() && !c.bring.is_empty(), "{name}");
            assert!(name == "Other" || (!c.sources.is_empty() && c.sources.iter().all(|s| page(s))), "{name}");
        }
    }

    #[test]
    fn the_words_are_whole_sentences() {
        let g = guides();
        let all = g.general.iter().chain(&g.readable).chain(g.platforms.values().flat_map(|c| c.take.iter().chain(&c.bring))).chain(g.games.values().flat_map(|x| &x.places));
        for t in all { assert!(t.trim() == t && t.ends_with('.') && t.chars().count() < 300 && !t.contains(['\u{2013}', '\u{2014}', '\\']), "{t}"); }
    }

    #[test]
    fn sources_stay_in_the_program() {
        let v = serde_json::to_string(guides()).unwrap();
        assert!(!v.contains("https://") && !v.contains("sources"));
    }
}
