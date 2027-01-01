//! What the person has taught StatRacers: which statistic a name means in a game. It is kept on this PC in `learned.json`, for
//! every card, and can be looked at and forgotten on the page of the game.
use crate::{model::{normal::{Learned, Lesson}, value::plain}, storage};
use std::{collections::BTreeMap, sync::{Mutex, MutexGuard, PoisonError}};

const FILE: &str = "learned.json";
/// More names than any game has; a damaged file cannot fill the memory.
const MOST: usize = 400;

type All = BTreeMap<String, Learned>;

/// A game of the list by its id, one of the person's own by its name.
fn place(game: &str, name: &str) -> String { if game.is_empty() { format!("own {}", plain(name)) } else { game.into() } }

/// One change at a time, or two would each write a file without the other's name.
fn alone() -> MutexGuard<'static, ()> { static LOCK: Mutex<()> = Mutex::new(()); LOCK.lock().unwrap_or_else(PoisonError::into_inner) }

fn load() -> All { read().unwrap_or_default() }
/// Nothing when there is a file that cannot be read. It must not be written over, because it may only be locked for a moment or
/// come from a newer version. A single name in it that is not understood does not cost the others.
fn read() -> Option<All> {
    if !storage::settings_file(FILE).is_some_and(|f| f.exists()) { return Some(All::new()); }
    storage::read_settings(FILE, false, |t| {
        let games: BTreeMap<String, BTreeMap<String, serde_json::Value>> = serde_json::from_str(t).ok()?;
        Some(games.into_iter().map(|(g, names)| (g, names.into_iter().filter_map(|(k, l)| Some((k, serde_json::from_value(l).ok()?))).collect())).collect())
    })
}
fn save(all: &All) -> bool { serde_json::to_string_pretty(all).is_ok_and(|t| storage::write_settings(FILE, &t)) }

pub fn of(game: &str, name: &str) -> Learned { load().remove(&place(game, name)).unwrap_or_default() }

/// Keeps new lessons; a newer one about the same name takes the place of the older. Says how many are new.
pub fn add(game: &str, name: &str, lessons: Learned) -> usize {
    if lessons.is_empty() { return 0; }
    let _alone = alone();
    let Some(mut all) = read() else { return 0 };
    let mine = all.entry(place(game, name)).or_default();
    let mut new = 0;
    for (key, l) in lessons { if !key.is_empty() && key.len() <= 200 && mine.get(&key) != Some(&l) && (mine.len() < MOST || mine.contains_key(&key)) { mine.insert(key, Lesson { said: l.said.chars().take(80).collect(), ..l }); new += 1; } }
    if new > 0 && !save(&all) { return 0; }
    new
}

pub fn forget(game: &str, name: &str, key: &str) -> bool {
    let _alone = alone();
    let Some(mut all) = read() else { return false };
    let at = place(game, name);
    let Some(mine) = all.get_mut(&at) else { return true };
    mine.remove(key);
    if mine.is_empty() { all.remove(&at); }
    save(&all)
}
