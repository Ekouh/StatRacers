//! Steam's public web interface, with the person's own key. The key travels in a header, which Steam allows, and not in the
//! address, because addresses end up in logs. Tested against a stand-in, not with a real key.
use super::{base, http::{self, escape}, json, Library, Owned, Part, Trouble};
use crate::{import::known, model::{games::{registry, Game}, value::Value}};
use serde_json::Value as Json;

fn ask(path: &str, key: &str, rest: &str) -> Result<http::Answer, Trouble> { http::get(&format!("{}{path}?{rest}", base("steam", "https://api.steampowered.com")), &[("x-webapi-key", key)]) }

/// The number or name in whatever people paste: the number, the name, or the address of any page of their profile.
fn profile_of(text: &str) -> &str {
    let t = text.trim().split(['?', '#']).next().unwrap_or_default();
    let after = ["/id/", "/profiles/"].iter().find_map(|m| t.split_once(m).map(|(_, r)| r));
    after.map_or_else(|| t.trim_end_matches('/').rsplit('/').next().unwrap_or_default(), |r| r.split('/').next().unwrap_or_default()).trim()
}

/// Whether this can only mean one profile. A bare name can be a stranger's: the name in the address of a profile is often not the one
/// its owner is known by, and someone else has that one.
pub fn exact(text: &str) -> bool { let p = profile_of(text); (p.len() == 17 && p.bytes().all(|b| b.is_ascii_digit())) || text.contains("/id/") || text.contains("/profiles/") }

/// Name and number of a profile. People paste the number, the name in the address of their profile, or the whole address.
pub fn who(key: &str, profile: &str) -> Result<(String, String), Trouble> {
    let p = profile_of(profile);
    if p.is_empty() { return Err(Trouble::Other("Enter the address or number of your Steam profile too.".into())); }
    // this goes into an address, and there a key has no business
    if p.eq_ignore_ascii_case(key) || (p.len() == 32 && p.bytes().all(|b| b.is_ascii_hexdigit())) { return Err(Trouble::Other("The key belongs in the other box. Here goes the address or number of your Steam profile.".into())); }
    let id = if p.len() == 17 && p.bytes().all(|b| b.is_ascii_digit()) { p.to_string() } else {
        let v = json(&ask("/ISteamUser/ResolveVanityURL/v1/", key, &format!("vanityurl={}", escape(p)))?)?;
        v["response"]["steamid"].as_str().map(str::to_string).ok_or_else(|| Trouble::Other("Steam knows no profile with this name. Copy the whole address of your profile, or use its 17 digits.".into()))?
    };
    let v = json(&ask("/ISteamUser/GetPlayerSummaries/v2/", key, &format!("steamids={id}"))?)?;
    let name = v["response"]["players"][0]["personaname"].as_str().ok_or_else(|| Trouble::Other("Steam knows no profile with this number.".into()))?;
    Ok((name.into(), id))
}

const HIDDEN: &str = "Steam does not show the games of this account. If it is yours, set Game details to public in the privacy settings of your Steam profile and try again.";

/// All games of the account with their time played. One list serves every game, so it is only asked for once in a run.
fn owned<'a>(key: &str, id: &str, shelf: &'a mut Option<Json>) -> Result<&'a Json, Trouble> {
    if shelf.is_none() { *shelf = Some(json(&ask("/IPlayerService/GetOwnedGames/v1/", key, &format!("steamid={}&include_appinfo=false&include_played_free_games=true", escape(id)))?)?); }
    Ok(shelf.as_ref().unwrap_or(&Json::Null))
}

pub fn library(key: &str, id: &str, shelf: &mut Option<Json>) -> Result<Library, Trouble> {
    let v = owned(key, id, shelf)?;
    if hidden(v) { return Err(Trouble::Other(HIDDEN.into())); }
    let games: Vec<Owned> = registry().games.iter().filter_map(|game| { let app = game.steam?; Some(Owned { game, platform: "PC", played: time(v, app).ok()?? > 0.0 }) }).collect();
    Ok(Library { others: v["response"]["games"].as_array().map_or(0, Vec::len).saturating_sub(games.len()), games })
}

/// `shelf` keeps the list of all games, which is the same for every game.
pub fn fetch(key: &str, id: &str, game: &Game, shelf: &mut Option<Json>) -> Result<Part, Trouble> {
    let app = game.steam.unwrap_or_default();
    let owned = owned(key, id, shelf)?;
    let (mut out, mut notes, mut short) = (Vec::new(), Vec::new(), None);
    match time(owned, app) {
        Ok(Some(f)) => out.extend(known(game, "playtime", Value::Number(f), "Counted by Steam")),
        Ok(None) => notes.push(format!("{} is not among the games of this Steam account.", game.name)),
        Err(()) => {
            notes.push(HIDDEN.into());
            short = Some(Trouble::Other(HIDDEN.into()));
        }
    }
    // achievements are a separate question, and many games or profiles have none to show
    match ask("/ISteamUserStats/GetPlayerAchievements/v1/", key, &format!("steamid={}&appid={app}", escape(id))) {
        Ok(a) if a.status == 200 => match serde_json::from_str::<Json>(&a.text).ok().and_then(|v| won(&v)) {
            Some((n, of)) => out.extend(known(game, "achievements", Value::Number(n), &format!("{n} of {of} on Steam"))),
            None if !out.is_empty() => notes.push("Steam shows no achievements for this game.".into()),
            None => {}
        },
        Ok(a) if matches!(a.status, 400 | 403) => if !out.is_empty() { notes.push("Steam shows no achievements for this game.".into()) },
        // that Steam does not answer now says nothing about the game, and the time played is kept
        other => {
            let none = "Steam did not answer about achievements. Try again later.";
            notes.push(none.into());
            short = Some(match other { Ok(a) if a.status == 429 => Trouble::of(&a), _ => short.unwrap_or_else(|| Trouble::Other(none.into())) });
        }
    }
    Ok((out, notes, short))
}

/// An answer without a list means that Steam hides it.
fn hidden(v: &Json) -> bool { v["response"]["game_count"].is_null() && v["response"]["games"].is_null() }

/// Seconds played, unless Steam hides it; a list without the game means that it is not owned.
fn time(v: &Json, app: u32) -> Result<Option<f64>, ()> {
    if hidden(v) { return Err(()); }
    Ok(v["response"]["games"].as_array().into_iter().flatten().find(|g| g["appid"] == app).and_then(|g| g["playtime_forever"].as_f64()).map(|m| m * 60.0))
}

fn won(v: &Json) -> Option<(f64, usize)> {
    let list = v["playerstats"]["achievements"].as_array()?;
    Some((list.iter().filter(|a| a["achieved"] == 1).count() as f64, list.len()))
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn a_profile_is_found_in_whatever_is_pasted() {
        for (text, want) in [("zoe", "zoe"), (" 76561190000000001 ", "76561190000000001"), ("https://steamcommunity.com/id/zoe/", "zoe"), ("https://steamcommunity.com/id/zoe/games/?tab=all", "zoe"), ("steamcommunity.com/profiles/76561190000000001?l=german", "76561190000000001"), ("", "")] { assert_eq!(profile_of(text), want, "{text}"); }
    }

    #[test]
    fn only_a_bare_name_can_be_a_strangers() {
        for (text, want) in [("zoe", false), (" 76561190000000001 ", true), ("https://steamcommunity.com/id/zoe/", true), ("steamcommunity.com/profiles/76561190000000001", true), ("7656119", false), ("", false)] { assert_eq!(exact(text), want, "{text}"); }
    }

    #[test]
    fn a_library_is_what_statracers_knows_of_it() {
        let app = |id: &str| registry().game(id).unwrap().steam.unwrap();
        let mut shelf = Some(json!({ "response": { "game_count": 4, "games": [{ "appid": app("forza-horizon-5"), "playtime_forever": 90 }, { "appid": app("nfs-heat"), "playtime_forever": 0 }, { "appid": 570, "playtime_forever": 4000 }, { "appid": 730, "playtime_forever": 1 }] } }));
        let l = library("", "", &mut shelf).unwrap();
        let mut found: Vec<(&str, bool)> = l.games.iter().map(|g| (g.game.id.as_str(), g.played)).collect();
        found.sort_unstable();
        assert_eq!((found, l.others), (vec![("forza-horizon-5", true), ("nfs-heat", false)], 2));
        assert!(matches!(library("", "", &mut Some(json!({ "response": {} }))), Err(Trouble::Other(t)) if t == HIDDEN));
        assert_eq!(library("", "", &mut Some(json!({ "response": { "game_count": 0 } }))).map(|l| (l.games.len(), l.others)).ok(), Some((0, 0)));
    }

    #[test]
    fn hidden_missing_and_zero_are_three_things() {
        assert_eq!(time(&json!({ "response": {} }), 7), Err(()));
        assert_eq!(time(&json!({ "response": { "game_count": 0 } }), 7), Ok(None));
        assert_eq!(time(&json!({ "response": { "game_count": 1, "games": [{ "appid": 7, "playtime_forever": 0 }] } }), 7), Ok(Some(0.0)));
        assert_eq!(time(&json!({ "response": { "game_count": 1, "games": [{ "appid": 7, "playtime_forever": 90 }] } }), 7), Ok(Some(5400.0)));
        assert_eq!(won(&json!({ "playerstats": { "achievements": [{ "achieved": 1 }, { "achieved": 0 }] } })), Some((1.0, 2)));
        assert_eq!(won(&json!({ "playerstats": { "success": false } })), None);
    }
}
