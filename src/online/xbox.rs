//! Xbox, through OpenXBL and the person's own key there. Microsoft offers no way of its own for a program without a server;
//! OpenXBL is a private company, and the interface says so. Only three fixed addresses are ever asked, and all of them only
//! read. Races or wins are not among the answers: what comes is the time played and the achievements of one game.
//! Tested against a stand-in, not with a real key.
use super::{base, http, Library, Owned, Part, Trouble};
use crate::{import::known, model::{games::{registry, Game}, value::{plain, Value}}};
use serde_json::Value as Json;

fn ask(key: &str, path: &str, body: Option<&str>) -> Result<Json, Trouble> {
    let url = format!("{}{path}", base("xbox", "https://api.xbl.io"));
    // the names of games in English, as they stand in the list
    let head = [("X-Authorization", key), ("Accept-Language", "en-US")];
    let a = match body { None => http::get(&url, &head)?, Some(b) => http::post(&url, &head, b, 30)? };
    understood(&a)
}

/// Xbox's own answer lies inside the one of OpenXBL, and has a status of its own.
fn understood(a: &http::Answer) -> Result<Json, Trouble> {
    let v: Json = serde_json::from_str(&a.text).unwrap_or(Json::Null);
    // only an answer that came from Xbox itself says something about the account there
    if a.status == 403 { return Err(Trouble::Other("OpenXBL refused the request (403). Try again later.".into())); }
    let code = if a.status == 200 { v["code"].as_u64().and_then(|c| u16::try_from(c).ok()).unwrap_or(200) } else { a.status };
    match code {
        200 if v["content"].is_object() => Ok(v["content"].clone()),
        200 => Err(Trouble::Other("The answer was not understood.".into())),
        401 => Err(Trouble::Key("The key was not accepted. Make a new one on xbl.io.".into())),
        403 => Err(Trouble::Other("Xbox does not show these values. The privacy settings of the Xbox account may forbid it.".into())),
        404 => Err(Trouble::Other("Xbox has nothing about this.".into())),
        429 => {
            let seconds = a.wait.or_else(|| u32::try_from(v["retryAfter"].as_u64()?).ok());
            let wait = seconds.map(|s| s.div_ceil(60).max(1));
            Err(Trouble::Wait(format!("OpenXBL allows only so many requests an hour. Try again in {}.", match wait { Some(1) => "a minute".into(), Some(m) => format!("{m} minutes"), None => "a while".to_string() }), seconds))
        }
        s => Err(Trouble::of(&http::Answer { status: s, text: String::new(), wait: None })),
    }
}

/// Gamertag and number of the account the key belongs to.
pub fn who(key: &str) -> Result<(String, String), Trouble> {
    let v = ask(key, "/v2/account", None)?;
    let user = &v["profileUsers"][0];
    let id = user["id"].as_str().filter(|i| !i.is_empty() && i.len() <= 20 && i.bytes().all(|b| b.is_ascii_digit())).ok_or_else(|| Trouble::Other("The answer was not understood.".into()))?;
    let tag = user["settings"].as_array().into_iter().flatten().find(|s| s["id"] == "Gamertag").and_then(|s| s["value"].as_str()).unwrap_or("Xbox account");
    Ok((tag.into(), id.into()))
}

fn titles<'a>(key: &str, shelf: &'a mut Option<Json>) -> Result<&'a Json, Trouble> {
    if shelf.is_none() { *shelf = Some(ask(key, "/v2/titles", None)?).filter(|t| t["titles"].is_array()); }
    shelf.as_ref().ok_or_else(|| Trouble::Other("The answer was not understood.".into()))
}

/// Everything in this list was started at least once.
pub fn library(key: &str, shelf: &mut Option<Json>) -> Result<Library, Trouble> {
    let v = titles(key, shelf)?;
    let known: Vec<(&'static Game, bool)> = registry().games.iter().filter(|g| super::serves("xbox", g)).map(|g| (g, alone(g))).collect();
    let games = known.iter().filter_map(|(game, _)| {
        let t = title(v, game)?;
        // on a console, unless Xbox knows it only from a PC
        let on = |what: &str| t.json["devices"].as_array().into_iter().flatten().filter_map(Json::as_str).any(|d| d.starts_with(what));
        Some(Owned { game, platform: if on("PC") && !on("Xbox") && game.platforms.iter().any(|p| p == "PC") { "PC" } else { "Xbox" }, played: true })
    }).collect();
    // the list also has apps, such as those for films
    let others = v["titles"].as_array().into_iter().flatten().filter(|t| t["type"].as_str().is_none_or(|k| k == "Game") && !known.iter().any(|(g, by_name)| fits(t, g, *by_name).is_some())).count();
    Ok(Library { games, others })
}

/// `shelf` keeps the list of all titles, which is the same for every game.
pub fn fetch(key: &str, me: &str, game: &Game, shelf: &mut Option<Json>) -> Result<Part, Trouble> {
    let titles = titles(key, shelf)?;
    let Some(t) = title(titles, game) else { return Ok((vec![], vec![format!("Xbox does not list {} for your account.", game.name)], None)) };
    let (mut out, mut notes, mut short) = (Vec::new(), Vec::new(), None);
    // a game without achievements comes with zeros everywhere: that is no value, not 0
    let a = &t.json["achievement"];
    match (a["currentAchievements"].as_f64(), a["currentGamerscore"].as_u64(), a["totalGamerscore"].as_u64().filter(|n| *n > 0)) {
        (Some(n), score, Some(all)) => out.extend(known(game, "achievements", Value::Number(n), &format!("{} of {all} Gamerscore on Xbox", score.unwrap_or_default()))),
        _ => notes.push("Xbox shows no achievements for this game.".into()),
    }
    let body = serde_json::json!({ "xuids": [me], "stats": [{ "name": "MinutesPlayed", "titleId": t.id }] }).to_string();
    match ask(key, "/v2/player/stats", Some(&body)).map(|v| minutes(&v)) {
        Ok(Some(m)) => out.extend(known(game, "playtime", Value::Number(m * 60.0), "Counted by Xbox")),
        Ok(None) => notes.push("Xbox shows no time played for this game.".into()),
        // what came already is kept
        Err(e) => {
            let text = format!("The time played did not come: {}", e.text());
            short = Some(if matches!(e, Trouble::Key(_) | Trouble::Wait(..)) { e } else { Trouble::Other(text.clone()) });
            notes.push(text);
        }
    }
    if !t.sure { for f in &mut out { f.sure = 70; f.note = format!("{}. Found by the name of the game, so please compare.", f.note); } }
    if let Some(other) = t.other { notes.push(format!("Xbox lists this game more than once. These are the values of the one you played last; the other one is {other}.")); }
    Ok((out, notes, short))
}

struct Title<'a> { json: &'a Json, id: String, /** Found by its number, not only by its name. */ sure: bool, /** On which devices another edition of it was played. */ other: Option<String> }

/// The name without signs and without the year this list puts behind some.
fn ours(n: &str) -> String { plain(n.split(" (").next().unwrap_or(n)) }

/// Whether no other game of the list has this name. Two of them are called Most Wanted.
pub fn alone(game: &Game) -> bool { registry().games.iter().filter(|g| ours(&g.name) == ours(&game.name)).count() == 1 }

/// Whether a title is this game: its number, and whether that is how it was known.
fn fits(t: &Json, game: &Game, by_name: bool) -> Option<(String, bool)> {
    let id = t["titleId"].as_str().filter(|i| !i.is_empty() && i.bytes().all(|b| b.is_ascii_digit()))?;
    let known = id.parse().is_ok_and(|n: u32| game.xbox.contains(&n));
    (known || (by_name && t["name"].as_str().is_some_and(|n| ours(n) == ours(&game.name)))).then(|| (id.to_string(), known))
}

/// The person's game among all their titles: by its number or by exactly the same name. Of several editions the one that
/// was played last; they are never added up.
fn title<'a>(v: &'a Json, game: &Game) -> Option<Title<'a>> {
    let by_name = alone(game);
    let mut found: Vec<(&Json, String, bool)> = v["titles"].as_array()?.iter().filter_map(|t| fits(t, game, by_name).map(|(i, known)| (t, i, known))).collect();
    let played = |t: &Json| t["titleHistory"]["lastTimePlayed"].as_str().unwrap_or_default().to_string();
    found.sort_by_key(|(t, _, _)| std::cmp::Reverse(played(t)));
    let (json, id, sure) = found.first()?;
    let devices = |t: &Json| Some(t["devices"].as_array()?.iter().filter_map(|d| d.as_str()).filter(|d| d.len() <= 20 && d.bytes().all(|b| b.is_ascii_alphanumeric())).collect::<Vec<_>>().join(", ")).filter(|d| !d.is_empty());
    Some(Title { json, id: id.clone(), sure: *sure, other: found.get(1).map(|(t, _, _)| devices(t).map_or_else(|| "an older edition".into(), |d| format!("for {d}"))) })
}

/// Minutes come as a text, or perhaps as a number. No value is not 0.
fn minutes(v: &Json) -> Option<f64> {
    v["statlistscollection"].as_array()?.iter().flat_map(|c| c["stats"].as_array().into_iter().flatten()).find(|s| s["name"] == "MinutesPlayed").and_then(|s| s["value"].as_f64().or_else(|| s["value"].as_str()?.trim().parse().ok())).filter(|m| m.is_finite() && *m >= 0.0)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn answer(status: u16, v: Json) -> http::Answer { http::Answer { status, text: v.to_string(), wait: None } }

    #[test]
    fn a_refusal_inside_an_answer_is_a_refusal() {
        assert_eq!(understood(&answer(200, json!({ "content": { "a": 1 }, "code": 200 }))), Ok(json!({ "a": 1 })));
        assert!(matches!(understood(&answer(200, json!({ "content": {}, "code": 401 }))), Err(Trouble::Key(_))));
        assert!(matches!(understood(&answer(401, json!({ "code": "INVALID_API_KEY" }))), Err(Trouble::Key(_))));
        // no reason to ask for another key, and only Xbox itself knows about privacy
        assert!(matches!(understood(&answer(403, json!({}))), Err(Trouble::Other(t)) if t.contains("OpenXBL refused")));
        assert!(matches!(understood(&answer(200, json!({ "content": {}, "code": 403 }))), Err(Trouble::Other(t)) if t.contains("privacy")));
        assert!(matches!(understood(&answer(200, json!({ "content": "nothing here", "code": 200 }))), Err(Trouble::Other(_))));
        assert!(understood(&answer(429, json!({ "code": "RATE_LIMIT_EXCEEDED", "retryAfter": 3600 }))).unwrap_err().text().contains("60 minutes"));
        assert!(matches!(understood(&answer(200, json!({ "content": {}, "code": 503 }))), Err(Trouble::Offline(_))));
    }

    #[test]
    fn the_right_game_or_none() {
        let v = json!({ "titles": [
            { "titleId": "1999574456", "name": "Forza Motorsport 7", "titleHistory": { "lastTimePlayed": "2020-01-01T00:00:00Z" } },
            { "titleId": "5", "name": "Need for Speed™ Undercover", "titleHistory": { "lastTimePlayed": "2012-01-02T18:00:00Z" } },
            { "titleId": "6", "name": "Need for Speed Undercover", "devices": ["PC"], "titleHistory": { "lastTimePlayed": "2011-01-02T18:00:00Z" } },
            { "titleId": "7", "name": "Need for Speed Most Wanted" },
            { "titleId": "8", "name": "Burnout™ Paradise", "devices": ["Xbox360"], "titleHistory": { "lastTimePlayed": "2026-12-01T18:00:00Z" } },
            { "titleId": "1037514907", "name": "Burnout Paradise Remastered", "titleHistory": { "lastTimePlayed": "2021-01-02T18:00:00Z" } },
        ] });
        let find = |id: &str| title(&v, registry().game(id).unwrap()).map(|t| (t.id, t.sure, t.other));
        assert_eq!(find("forza-motorsport-7"), Some(("1999574456".into(), true, None)));
        // part of a name is another game
        assert_eq!(find("forza-motorsport"), None);
        assert_eq!(find("nfs-undercover"), Some(("5".into(), false, Some("for PC".into()))));
        // the one played last counts, also when only the older edition is known by its number
        assert_eq!(find("burnout-paradise"), Some(("8".into(), false, Some("an older edition".into()))));
        // the name alone cannot tell the one of 2005 from the one of 2012, so it is not offered for them
        assert_eq!((find("nfs-most-wanted-2005"), find("nfs-most-wanted-2012")), (None, None));
        for (id, yes) in [("nfs-most-wanted-2005", false), ("nfs-most-wanted-2012", false), ("nfs-undercover", true), ("forza-horizon-5", true), ("gran-turismo-7", false)] { assert_eq!(super::super::serves("xbox", registry().game(id).unwrap()), yes, "{id}"); }
    }

    #[test]
    fn a_library_has_each_game_once_and_no_apps() {
        let mut shelf = Some(json!({ "titles": [
            { "titleId": "2030093255", "name": "Forza Horizon 5", "type": "Game", "devices": ["PC", "XboxSeries"] },
            { "titleId": "5", "name": "Need for Speed™ Undercover", "type": "Game", "devices": ["Xbox360"] },
            { "titleId": "6", "name": "Need for Speed Undercover", "type": "Game", "devices": ["PC"] },
            { "titleId": "9", "name": "Halo", "type": "Game", "devices": ["Xbox360"] },
            { "titleId": "10", "name": "Netflix", "type": "App", "devices": ["XboxOne"] },
        ] }));
        let l = library("", &mut shelf).unwrap();
        let mut found: Vec<(&str, &str)> = l.games.iter().map(|g| (g.game.id.as_str(), g.platform)).collect();
        found.sort_unstable();
        assert_eq!((found, l.others), (vec![("forza-horizon-5", "Xbox"), ("nfs-undercover", "Xbox")], 1));
    }

    #[test]
    fn missing_minutes_are_not_zero() {
        let of = |v: Json| minutes(&json!({ "groups": [], "statlistscollection": [{ "stats": v }] }));
        assert_eq!(of(json!([{ "name": "MinutesPlayed", "value": "1220" }])), Some(1220.0));
        assert_eq!(of(json!([{ "name": "MinutesPlayed", "value": 1220 }])), Some(1220.0));
        assert_eq!(of(json!([{ "name": "MinutesPlayed", "value": "0" }])), Some(0.0));
        assert_eq!((of(json!([])), of(json!([{ "name": "MinutesPlayed" }])), minutes(&json!({}))), (None, None, None));
    }
}
