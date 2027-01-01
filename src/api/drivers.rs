//! Which names in result files are the person's own, for each kind of file. They are remembered from the moment the person has
//! said so, in `drivers.json` on this PC and never in a profile, so that no later import has to ask again.
use crate::{import::races::Person, storage};
use serde::{Deserialize, Serialize};
use std::{collections::BTreeMap, sync::{Mutex, MutexGuard, PoisonError}};

const FILE: &str = "drivers.json";
/// More names than anyone drives under; a damaged file cannot fill the memory.
const MOST: usize = 30;

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Me { pub id: String, pub name: String }

type All = BTreeMap<String, Vec<Me>>;

fn alone() -> MutexGuard<'static, ()> { static LOCK: Mutex<()> = Mutex::new(()); LOCK.lock().unwrap_or_else(PoisonError::into_inner) }

/// Nothing when there is a file that cannot be read: it may only be locked for a moment, and is not written over.
fn read() -> Option<All> {
    if !storage::settings_file(FILE).is_some_and(|f| f.exists()) { return Some(All::new()); }
    storage::read_settings(FILE, false, |t| serde_json::from_str(t).ok())
}
fn save(all: &All) -> bool { serde_json::to_string_pretty(all).is_ok_and(|t| storage::write_settings(FILE, &t)) }

pub fn all() -> All { read().unwrap_or_default() }
pub fn of(reader: &str) -> Vec<Me> { all().remove(reader).unwrap_or_default() }

/// Keeps what the person has just chosen among `people`. A name that was there to choose and was left out is theirs no more; one
/// that these files do not mention stays, because it can be a second account.
pub fn remember(reader: &str, people: &[Person], chosen: &[String]) {
    let _alone = alone();
    let Some(mut all) = read() else { return };
    let was = all.remove(reader).unwrap_or_default();
    let mut now: Vec<Me> = people.iter().filter(|p| chosen.contains(&p.id)).map(|p| Me { id: p.id.clone(), name: p.name.chars().take(80).collect() }).collect();
    let mine = among(&was, people);
    now.extend(was.iter().filter(|m| !people.iter().any(|p| p.id == m.id || (mine.contains(&p.id) && p.name == m.name))).cloned());
    now.truncate(MOST);
    if now == was { return; }
    if !now.is_empty() { all.insert(reader.into(), now); }
    save(&all);
}

pub fn forget(reader: &str) -> bool {
    let _alone = alone();
    let Some(mut all) = read() else { return false };
    all.remove(reader).is_none() || save(&all)
}

/// Those among `people` that are the person for certain: by their number, or by a name only one of them has.
pub fn among(known: &[Me], people: &[Person]) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for m in known {
        let named: Vec<&Person> = people.iter().filter(|p| !m.name.trim().is_empty() && p.name.trim() == m.name.trim()).collect();
        let found = people.iter().find(|p| p.id == m.id).or_else(|| if named.len() == 1 { Some(named[0]) } else { None });
        if let Some(p) = found { if !out.contains(&p.id) { out.push(p.id.clone()); } }
    }
    out
}

/// The person behind a Steam account in Steam's files on this PC. A folder there is named after the account's number, counted from
/// the first one there is.
pub fn on_steam(id: &str) -> Option<Me> { Some(Me { id: id.parse::<u64>().ok()?.checked_sub(76_561_197_960_265_728)?.to_string(), name: String::new() }) }

#[cfg(test)]
mod tests {
    use super::*;

    fn person(id: &str, name: &str) -> Person { Person { id: id.into(), name: name.into(), sessions: 1, me: false } }
    fn me(id: &str, name: &str) -> Me { Me { id: id.into(), name: name.into() } }

    #[test]
    fn someone_is_only_found_when_it_is_certain() {
        let people = [person("1", "Zoë"), person("2", "Max"), person("3", "Max")];
        assert_eq!(among(&[me("1", "an older name")], &people), ["1"]);
        // another game writes another number for the same name
        assert_eq!(among(&[me("9", "Zoë")], &people), ["1"]);
        // two people of one name, nobody of that name, and a name that was left empty
        assert!(among(&[me("9", "Max")], &people).is_empty() && among(&[me("9", "Ann")], &people).is_empty() && among(&[me("9", "")], &[person("5", "")]).is_empty());
        assert_eq!(among(&[on_steam("76561197960265731").unwrap()], &people), ["3"]);
        assert!(on_steam("").is_none() && on_steam("7").is_none());
        assert_eq!(among(&[me("1", "Zoë"), me("2", "Max"), me("9", "Zoë")], &people), ["1", "2"]);
    }
}
