//! Games beside a profile, every way of getting values into them, and the optional services, against a stand-in on this PC.
mod common;
use common::{start, Room};
use serde_json::{json, Value};
use std::{fs, io::{BufRead, BufReader, Read, Write}, net::TcpListener, path::Path, sync::{Mutex, OnceLock}};

/// What the stand-in was asked: method and address, headers, contents.
static HEARD: Mutex<Vec<(String, String, String)>> = Mutex::new(vec![]);
fn heard() -> Vec<(String, String, String)> { std::mem::take(&mut HEARD.lock().unwrap()) }

/// Plays Garage 61, Steam and two AI services. The key decides how it behaves.
fn stand_in() -> &'static str {
    static ADDRESS: OnceLock<String> = OnceLock::new();
    ADDRESS.get_or_init(|| {
        let server = TcpListener::bind("127.0.0.1:0").unwrap();
        let address = format!("http://{}", server.local_addr().unwrap());
        std::thread::spawn(move || for stream in server.incoming() {
            let Ok(mut stream) = stream else { continue };
            let mut r = BufReader::new(stream.try_clone().unwrap());
            let (mut first, mut head) = (String::new(), String::new());
            if r.read_line(&mut first).unwrap_or(0) == 0 { continue; }
            loop { let mut l = String::new(); if r.read_line(&mut l).unwrap_or(0) == 0 || l.trim().is_empty() { break; } head += &l.to_lowercase(); }
            let n = head.lines().find_map(|l| l.strip_prefix("content-length:")).and_then(|n| n.trim().parse().ok()).unwrap_or(0);
            let mut body = vec![0; n];
            let _ = r.read_exact(&mut body);
            let body = String::from_utf8_lossy(&body).into_owned();
            let path = first.split(' ').nth(1).unwrap_or_default().to_string();
            let (status, text, more) = answer(&path, &head, &body);
            HEARD.lock().unwrap().push((first.trim().into(), head, body));
            let _ = write!(stream, "HTTP/1.1 {status}\r\nContent-Type: application/json\r\nConnection: close\r\n{more}Content-Length: {}\r\n\r\n{text}", text.len());
        });
        statracers::online::stand_in(&address);
        address
    })
}

fn answer(path: &str, head: &str, body: &str) -> (&'static str, String, &'static str) {
    let ok = |v: Value| ("200 OK", v.to_string(), "");
    let has = |s: &str| head.contains(s) || path.contains(s);
    if has("wrong") { return ("401 Unauthorized", json!({ "message": "SECRET words of the service" }).to_string(), ""); }
    if has("busy") { return ("429 Too Many Requests", "{}".into(), "Retry-After: 7\r\n"); }
    if has("elsewhere") { return ("302 Found", String::new(), "Location: /garage61/me\r\n"); }
    if has("page") { return ("200 OK", "<html>Sign in</html>".into(), ""); }
    let at = path.split('?').next().unwrap_or_default();
    match at {
        "/garage61/me" => ok(json!({ "slug": "zoe-r", "firstName": "Zoë", "lastName": "R", "apiPermissions": if has("poor") { json!([]) } else { json!(["driving_data"]) } })),
        "/garage61/me/accounts" => ok(json!({ "items": [{ "platform": "iracing", "ratings": [{ "category": "Formula Car", "type": "iRating", "rating": 3127 }] }], "total": 1 })),
        "/garage61/me/statistics" => ok(json!({ "drivingStatistics": [{ "day": "2026-01-10", "car": 3, "track": 12, "sessionType": 3, "events": 1, "timeOnTrack": 3600, "lapsDriven": 40, "cleanLapsDriven": 31 }] })),
        "/garage61/cars" => ok(json!({ "items": [{ "id": 3, "name": "Dallara F3" }] })),
        "/garage61/tracks" => ok(json!({ "items": [{ "id": 12, "name": "Suzuka", "variant": "GP" }] })),
        "/steam/ISteamUser/ResolveVanityURL/v1/" => ok(json!({ "response": if has("vanityurl=zoe%20r") { json!({ "success": 1, "steamid": "76561190000000001" }) } else { json!({ "success": 42 }) } })),
        "/steam/ISteamUser/GetPlayerSummaries/v2/" => ok(json!({ "response": { "players": [{ "personaname": "Zoë" }] } })),
        "/steam/IPlayerService/GetOwnedGames/v1/" => ok(json!({ "response": { "game_count": 1, "games": [{ "appid": 266410, "playtime_forever": 90 }] } })),
        "/steam/ISteamUserStats/GetPlayerAchievements/v1/" => ("400 Bad Request", json!({ "playerstats": { "success": false } }).to_string(), ""),
        "/claude/v1/models" | "/own/v1/models" => ok(json!({ "data": [{ "id": "seer:latest" }] })),
        "/claude/v1/messages" => {
            let v: Value = serde_json::from_str(body).unwrap();
            let picture = v["messages"][0]["content"][0]["source"]["data"].as_str().unwrap_or_default();
            assert!(picture.starts_with("/9j/") && v["output_config"]["format"]["type"] == "json_schema" && v.get("temperature").is_none());
            if has("declines") { return ok(json!({ "stop_reason": "refusal", "content": [] })); }
            ok(json!({ "stop_reason": "end_turn", "content": [{ "type": "thinking", "thinking": "" }, { "type": "text", "text": "{\"values\":[{\"statistic\":\"races\",\"name\":\"Total Races\",\"text\":\"1,284\",\"clear\":true}]}" }] }))
        }
        "/own/v1/chat/completions" => ok(json!({ "choices": [{ "message": { "content": "Sure! {\"values\":[{\"statistic\":\"wins\",\"name\":\"Wins\",\"text\":\"97\",\"clear\":true}]}" } }] })),
        _ => ("404 Not Found", "{}".into(), ""),
    }
}

fn game(card: &Value, key: &str) -> Value { card["racer"]["games"].as_array().unwrap().iter().find(|g| g["key"] == key).unwrap().clone() }
fn entry(card: &Value, game_key: &str, key: &str) -> Value { game(card, game_key)["entries"].as_array().unwrap().iter().find(|e| e["key"] == key).cloned().unwrap_or_default() }

/// The card with one game on it, as after "Add a game".
fn with_game(r: &Room, id: &str, platform: &str) -> Value {
    let mut card = r.ask("start", json!({}));
    card["racer"]["games"] = json!([{ "key": id, "game": id, "platform": platform }]);
    r.edit(&card, json!({ "name": "Zoë" }))
}

/// Reviews a haul and takes over what is chosen by itself, as when the person only presses the button.
fn import(r: &Room, card: &Value, key: &str, haul: &Value, change: impl Fn(&mut Value)) -> Value {
    let mut rows = r.ask("review", json!({ "racer": card["racer"], "game": key, "haul": haul }))["rows"].clone();
    change(&mut rows);
    let mut card = card.clone();
    card["racer"] = r.ask("take", json!({ "racer": card["racer"], "game": key, "source": haul["source"], "rows": rows }))["racer"].clone();
    r.edit(&card, json!({}))
}

#[test]
fn games_are_kept_in_a_file_beside_the_profile() {
    let r = start(None);
    let file = r.folder.join("zoe.txt");
    let games = r.folder.join("zoe.games.json");
    // a driver without games gets no second file
    r.person.will(Some(file.clone()));
    r.save(&r.edit(&r.ask("start", json!({})), json!({ "name": "Zoë" })), false);
    assert!(!games.exists());
    let mut card = with_game(&r, "iracing", "PC");
    card["racer"]["alias"] = json!("ZR 7");
    assert_eq!(r.edit(&card, json!({}))["dirty"], true);
    let saved = r.save(&card, false);
    assert_eq!((saved["dirty"].as_bool(), saved["racer"]["alias"].as_str()), (Some(false), Some("ZR 7")));
    assert!(games.exists() && !fs::read_to_string(&file).unwrap().contains("iracing"));
    // a new card has no games; the old ones come back with their profile, also after a restart
    assert_eq!(r.ask("new", json!({}))["racer"]["games"], json!([]));
    let r = r.again(None);
    let opened = r.ask("open", json!({ "path": file }));
    assert_eq!((opened["racer"]["games"][0]["game"].as_str(), opened["dirty"].as_bool()), (Some("iracing"), Some(false)));
    // a changed game alone is something to save, and undoing it is not
    let mut other = opened.clone();
    other["racer"]["games"][0]["favourite"] = json!(true);
    assert_eq!(r.edit(&other, json!({}))["dirty"], true);
    assert_eq!(r.edit(&opened, json!({}))["dirty"], false);
    // the interface may leave the games out when they did not change
    assert_eq!(r.ask("sync", json!({ "profile": opened["profile"], "view": opened["view"] }))["dirty"], false);
    // removing the last game empties the file, or the game would be back the next time
    let mut none = opened;
    none["racer"] = json!({});
    r.save(&r.edit(&none, json!({})), false);
    assert_eq!(r.ask("open", json!({ "path": file }))["racer"]["games"], json!([]));
}

#[test]
fn a_file_with_games_that_cannot_be_read_is_never_lost() {
    let r = start(None);
    let file = r.folder.join("zoe.txt");
    let games = r.folder.join("zoe.games.json");
    for bad in ["{ broken", r#"{"version":99,"alias":"from the future"}"#] {
        fs::write(&file, "Driver Name=Zoë\n").unwrap();
        fs::write(&games, bad).unwrap();
        let opened = r.ask("open", json!({ "path": file }));
        assert!(opened["notes"][0].as_str().unwrap().starts_with("The games of this driver were not loaded"), "{opened}");
        assert_eq!(opened["profile"]["name"], "Zoë");
        // saving the card alone leaves it where it is
        let card = r.save(&r.edit(&opened, json!({ "team": "Blue" })), false);
        assert_eq!((card["dirty"].as_bool(), fs::read_to_string(&games).unwrap().as_str()), (Some(false), bad));
        // new games move it aside
        let mut card = card;
        card["racer"]["games"] = json!([{ "key": "iracing", "game": "iracing" }]);
        assert_eq!(r.save(&r.edit(&card, json!({})), false)["dirty"], false);
        let aside = fs::read_dir(&r.folder).unwrap().flatten().find(|f| f.file_name().to_string_lossy().contains("unreadable")).expect("the old file is kept").path();
        assert_eq!(fs::read_to_string(&aside).unwrap(), bad);
        fs::remove_file(aside).unwrap();
        assert!(fs::read_to_string(&games).unwrap().contains("iracing"));
    }
}

#[test]
fn the_games_of_another_driver_are_not_replaced_silently() {
    let r = start(None);
    let max = r.folder.join("max.txt");
    fs::write(&max, "Driver Name=Max\n").unwrap();
    fs::write(r.folder.join("max.games.json"), r#"{"version":1,"alias":"Max"}"#).unwrap();
    let card = with_game(&r, "iracing", "PC");
    r.person.will(Some(max.clone()));
    assert_eq!(r.save(&card, true)["cancelled"], true);
    assert!(r.person.asked()[1].starts_with("max.games.json holds the games of the driver"));
    assert!(fs::read_to_string(&max).unwrap().contains("Max"));
    r.person.0.lock().unwrap().yes = true;
    r.person.will(Some(max.clone()));
    assert_eq!(r.save(&card, true)["dirty"], false);
    // when another program changes only the games, that is noticed too
    fs::write(r.folder.join("max.games.json"), r#"{"version":1,"alias":"Elsewhere"}"#).unwrap();
    assert_eq!(r.save(&r.edit(&card, json!({ "team": "x" })), false)["changed"].as_str(), max.to_str());
    // and if the profile cannot be written, no games are left behind without it
    r.person.will(Some(r.folder.join("a folder.txt")));
    fs::create_dir(r.folder.join("a folder.txt")).unwrap();
    assert!(r.save(&card, true)["error"].is_string() && !r.folder.join("a folder.games.json").exists());
}

#[test]
fn what_changes_while_a_card_is_saved_is_not_lost() {
    let r = start(None);
    let file = r.folder.join("zoe.txt");
    let card = with_game(&r, "iracing", "PC");
    let saving = |meanwhile: &dyn Fn()| {
        r.person.will(Some(file.clone()));
        r.person.asked();
        std::thread::scope(|s| {
            let thinking = r.person.1.lock().unwrap();
            let first = s.spawn(|| r.save(&card, true));
            while r.person.0.lock().unwrap().asked.is_empty() { std::thread::yield_now(); }
            meanwhile();
            drop(thinking);
            first.join().unwrap()
        })
    };
    // an edit that comes meanwhile stays, and still has to be saved
    let mut later = card.clone();
    later["racer"]["alias"] = json!("Later");
    let saved = saving(&|| { r.edit(&later, json!({})); });
    assert_eq!((saved["dirty"].as_bool(), saved["racer"]["alias"].as_str()), (Some(true), Some("Later")));
    assert!(r.api.unsaved() && !fs::read_to_string(r.folder.join("zoe.games.json")).unwrap().contains("Later"));
    // another card that comes meanwhile is not replaced by the saved one
    let saved = saving(&|| { r.ask("new", json!({})); });
    assert_eq!((saved["gone"].as_bool(), saved["profile"].is_null()), (Some(true), true));
    let now = r.ask("start", json!({}));
    assert_eq!((now["file"].clone(), now["racer"]["games"].clone(), now["dirty"].as_bool()), (Value::Null, json!([]), Some(false)));
    assert!(fs::read_to_string(&file).unwrap().contains("Driver Name=Zoë"));
}

#[cfg(windows)]
#[test]
fn a_profile_and_its_games_are_saved_together_or_not_at_all() {
    use std::os::windows::fs::OpenOptionsExt;
    let hold = |f: &Path| fs::OpenOptions::new().read(true).share_mode(0).open(f).unwrap();
    let r = start(None);
    let (file, games) = (r.folder.join("zoe.txt"), r.folder.join("zoe.games.json"));
    r.person.will(Some(file.clone()));
    r.save(&with_game(&r, "iracing", "PC"), false);
    let (old, old_games) = (fs::read(&file).unwrap(), fs::read(&games).unwrap());
    let mut card = r.ask("open", json!({ "path": file }));
    card["racer"]["alias"] = json!("ZR 7");
    // the profile is held by another program: the games stay as they were too
    let held = hold(&file);
    assert!(r.save(&r.edit(&card, json!({ "team": "New" })), false)["error"].as_str().unwrap().contains("not saved"));
    drop(held);
    assert_eq!((fs::read(&file).unwrap(), fs::read(&games).unwrap()), (old, old_games.clone()));
    assert!(r.api.unsaved());
    // games that cannot be read at this moment are not taken for "no games", and not replaced later
    let held = hold(&games);
    let opened = r.ask("open", json!({ "path": file }));
    assert!(opened["notes"][0].as_str().unwrap().starts_with("The games of this driver were not loaded"), "{opened}");
    drop(held);
    let saved = r.save(&r.edit(&opened, json!({ "team": "New" })), false);
    assert_eq!((saved["dirty"].as_bool(), fs::read(&games).unwrap()), (Some(false), old_games.clone()));
    let mut with = opened;
    with["racer"]["alias"] = json!("Another");
    let saved = r.save(&r.edit(&with, json!({})), false);
    let aside = r.folder.join("zoe.games.unreadable.json");
    assert!(saved["notes"][0].as_str().unwrap().contains("zoe.games.unreadable.json"), "{saved}");
    assert_eq!(fs::read(&aside).unwrap(), old_games);
}

#[test]
fn saving_under_the_same_name_asks_when_the_file_changed() {
    let r = start(None);
    let file = r.folder.join("zoe.txt");
    r.person.will(Some(file.clone()));
    r.save(&with_game(&r, "iracing", "PC"), false);
    let card = r.edit(&r.ask("open", json!({ "path": file })), json!({ "team": "Mine" }));
    fs::write(r.folder.join("zoe.games.json"), r#"{"alias":"From another PC"}"#).unwrap();
    r.person.asked();
    r.person.will(Some(file.clone()));
    assert_eq!(r.save(&card, true)["cancelled"], true);
    assert!(r.person.asked()[1].contains("changed by another program"));
    assert!(fs::read_to_string(r.folder.join("zoe.games.json")).unwrap().contains("From another PC"));
}

#[test]
fn only_ways_that_exist_are_offered() {
    let r = start(None);
    let ways = |g: &str, p: &str| r.ask("methods", json!({ "game": g, "platform": p }));
    let ids = |v: &Value| v.as_array().unwrap().iter().map(|x| x["id"].as_str().unwrap().to_string()).collect::<Vec<_>>();
    let iracing = ways("iracing", "PC");
    assert_eq!((ids(&iracing["folders"]), ids(&iracing["exports"]), ids(&iracing["services"])), (vec!["steam-local".to_string()], vec!["iracing-results".into()], vec!["garage61".into(), "steam".into()]));
    assert_eq!(iracing["services"][0]["state"], "disabled");
    let gt7 = ways("gran-turismo-7", "PlayStation");
    assert_eq!((ids(&gt7["folders"]).len(), ids(&gt7["exports"]).len(), ids(&gt7["services"]).len()), (0, 0, 0));
    // the same game on a console has no files on this PC
    assert!(ids(&ways("assetto-corsa-competizione", "PC")["folders"]).contains(&"acc-results".to_string()));
    assert!(ids(&ways("assetto-corsa-competizione", "Xbox")["folders"]).is_empty());
    assert!(ids(&ways("", "PC")["folders"]).is_empty() && ids(&ways("made-up", "PC")["services"]).is_empty());
    assert!(r.ask("from-folder", json!({ "game": "gran-turismo-7", "reader": "ac-results" }))["error"].is_string());
}

#[test]
fn a_table_is_reviewed_and_disagreements_stay_visible() {
    let r = start(None);
    let mut card = with_game(&r, "gran-turismo-7", "PlayStation");
    card["racer"]["games"][0]["entries"] = json!([{ "key": "wins", "now": { "value": 90, "source": { "kind": "typed" }, "date": "2026-01-01", "checked": true } }]);
    let card = r.edit(&card, json!({}));
    let list = r.folder.join("league.csv");
    fs::write(&list, "Driver,Races,Wins,Favourite snack\nMax,10,1,Tea\nZoë,120,97,Crisps\n").unwrap();
    r.person.will(Some(list.clone()));
    let path = r.ask("pick-data", json!({}))["paths"][0].clone();
    assert_eq!(r.ask("from-data", json!({ "game": "gran-turismo-7", "path": path }))["lines"], json!(["Max · 10 · 1 · Tea", "Zoë · 120 · 97 · Crisps"]));
    let haul = r.ask("from-data", json!({ "game": "gran-turismo-7", "path": path, "line": 1 }))["haul"].clone();
    let after = import(&r, &card, "gran-turismo-7", &haul, |rows| {
        let by = |k: &str| rows.as_array().unwrap().iter().find(|x| x["label"].as_str().unwrap().to_lowercase().contains(k)).unwrap().clone();
        assert_eq!((by("races")["use"].as_bool(), by("races")["state"].as_str()), (Some(true), Some("new")));
        assert_eq!((by("wins")["use"].as_bool(), by("wins")["state"].as_str(), by("wins")["now"]["value"].as_i64()), (Some(false), Some("differs"), Some(90)));
    });
    assert_eq!(entry(&after, "gran-turismo-7", "races")["now"]["value"], 120);
    let wins = entry(&after, "gran-turismo-7", "wins");
    assert_eq!((wins["now"]["value"].as_i64(), wins["others"][0]["value"].as_i64(), wins["others"][0]["source"]["name"].as_str()), (Some(90), Some(97), Some("league.csv")));
    // a table's word is not checked until a person says so, a typed value is
    assert_eq!((entry(&after, "gran-turismo-7", "races")["now"]["checked"].as_bool(), wins["now"]["checked"].as_bool()), (Some(false), Some(true)));
    for (name, text) in [("empty.csv", ""), ("broken.json", "{"), ("prose.txt", "hello")] {
        fs::write(r.folder.join(name), text).unwrap();
        assert!(r.ask("from-data", json!({ "game": "gran-turismo-7", "path": r.folder.join(name) }))["error"].as_str().unwrap().contains("could not be used"), "{name}");
    }
    let sums = r.ask("portfolio", json!({ "racer": after["racer"] }));
    assert_eq!(sums["sums"].as_array().unwrap().iter().find(|s| s["id"] == "wins").unwrap()["total"].as_f64(), Some(90.0));
}

#[test]
fn a_result_file_of_the_game_can_be_dropped_on_its_page() {
    let r = start(None);
    let driver = |name: &str, me: u8, place: u8| format!("<Driver><Name>{name}</Name><isPlayer>{me}</isPlayer><GridPos>{place}</GridPos><Position>{place}</Position><Laps>5</Laps><FinishStatus>Finished Normally</FinishStatus></Driver>");
    let file = r.folder.join("2026_12_30_12_00_00-01R1.xml");
    fs::write(&file, format!("<?xml version=\"1.0\"?><rFactorXML version=\"1.0\"><RaceResults><PlayerFile>Alan Reyes</PlayerFile><DateTime>1456939641</DateTime><TrackVenue>Taruma</TrackVenue><TrackLength>3000</TrackLength><Race><DateTime>1456941184</DateTime>{}{}</Race></RaceResults></rFactorXML>", driver("Alan Reyes", 1, 1), driver("Kim", 0, 2))).unwrap();
    r.person.will(Some(file.clone()));
    let path = r.ask("pick-data", json!({}))["paths"][0].clone();
    let got = r.ask("from-data", json!({ "game": "le-mans-ultimate", "path": path }));
    assert_eq!((got["read"].as_i64(), got["people"].as_array().map(Vec::len)), (Some(1), Some(1)), "{got}");
    let haul = &got["haul"];
    let value = |k: &str| haul["findings"].as_array().unwrap().iter().find(|f| f["stat"] == k || f["key"] == k || f["common"] == k).cloned();
    assert!(value("races").is_some() && value("wins").is_some(), "{haul}");
}

/// Writes a table and imports it, as when the person drops it on the page of the game.
fn table(r: &Room, card: &Value, key: &str, file: &str, text: &str, change: impl Fn(&mut Value)) -> (Value, Value) {
    let path = r.folder.join(file);
    fs::write(&path, text).unwrap();
    let haul = r.ask("from-data", json!({ "game": game(card, key)["game"], "path": path }))["haul"].clone();
    let mut rows = r.ask("review", json!({ "racer": card["racer"], "game": key, "haul": haul }))["rows"].clone();
    change(&mut rows);
    let answer = r.ask("take", json!({ "racer": card["racer"], "game": key, "source": haul["source"], "rows": rows, "levels": [10, null, 10, 10, 10, 10, 10, 10, 10] }));
    let mut card = card.clone();
    card["racer"] = answer["racer"].clone();
    (r.edit(&card, json!({})), answer)
}

#[test]
fn all_games_together_follow_every_import_by_themselves() {
    let r = start(None);
    let mut card = with_game(&r, "test-drive-unlimited-solar-crown", "PC");
    card["racer"]["games"].as_array_mut().unwrap().push(json!({ "key": "iracing", "game": "iracing", "platform": "PC" }));
    let card = r.edit(&card, json!({}));
    let solar = "test-drive-unlimited-solar-crown";
    let now = |card: &Value| r.ask("portfolio", json!({ "racer": card["racer"] }));
    let total = |v: &Value, id: &str| v["sums"].as_array().unwrap().iter().find(|s| s["id"] == id).map(|s| s["total"].as_f64().unwrap());
    assert_eq!((now(&card)["sums"].clone(), now(&card)["levels"].clone()), (json!([]), Value::Null));
    // the first game, in its own words
    let (one, said) = table(&r, &card, solar, "solar.csv", "Name;Value\nNumber of races completed;1495\nNumber of 1st place finishes;1057\nNumber of 2nd place finishes;229\nNumber of 3rd place finishes;76\nDistance traveled;14357.7 mi\nDistance traveled with favorite car;1041.8 mi\n", |_| ());
    assert_eq!((said["taken"].as_i64(), said["began"].as_bool()), (Some(6), Some(true)));
    let t = now(&one);
    assert_eq!((total(&t, "races"), total(&t, "wins"), total(&t, "podiums")), (Some(1495.0), Some(1057.0), Some(1362.0)));
    // the driver statistics follow, and those no game knows stay as they were: Pace first, Racecraft fourth
    let craft = t["levels"][3].as_i64().unwrap();
    assert_eq!((t["levels"][0].as_i64(), t["levels"][1].is_null(), craft > 60, t["ratings"][3]["parts"][0]["title"].as_str()), (Some(10), true, true, Some("Test Drive Unlimited Solar Crown")));
    // the second game adds to it and replaces nothing
    let (two, said) = table(&r, &one, "iracing", "iracing.csv", "Name;Value\nStarts;300\nWins;12\nTop 3;45\n", |_| ());
    assert_eq!(said["began"], false);
    let t = now(&two);
    assert_eq!((total(&t, "races"), total(&t, "wins"), t["levels"][3].as_i64().unwrap() < craft), (Some(1795.0), Some(1069.0), true));
    let wins = t["sums"].as_array().unwrap().iter().find(|s| s["id"] == "wins").unwrap();
    assert_eq!((wins["work"].as_str(), wins["parts"][0]["reading"]["said"].as_str(), wins["parts"][1]["reading"]["source"]["name"].as_str()), (Some("1,057 + 12 = 1,069"), Some("Number of 1st place finishes"), Some("iracing.csv")));
    // the same file again changes nothing, a newer one with more wins replaces its own value only
    let (same, _) = table(&r, &two, "iracing", "copy of iracing.csv", "Name;Value\nStarts;300\nWins;12\nTop 3;45\n", |_| ());
    assert_eq!(total(&now(&same), "wins"), Some(1069.0));
    let (more, _) = table(&r, &same, "iracing", "iracing later.csv", "Name;Value\nStarts;310\nWins;15\nTop 3;50\n", |_| ());
    assert_eq!((total(&now(&more), "wins"), total(&now(&more), "races")), (Some(1072.0), Some(1805.0)));
    // taking the newer file away brings the older values back, taking the game away its share
    let later = now(&more)["places"]["iracing"].as_array().unwrap().iter().find(|p| p["file"].as_str().unwrap().ends_with("later.csv")).unwrap()["id"].clone();
    let back = r.ask("drop-source", json!({ "racer": more["racer"], "game": "iracing", "place": later }));
    assert_eq!((back["gone"].as_i64(), total(&now(&back), "wins")), (Some(3), Some(1069.0)));
    let mut alone = back.clone();
    alone["racer"]["games"].as_array_mut().unwrap().retain(|g| g["key"] == solar);
    assert_eq!((total(&now(&alone), "wins"), now(&alone)["levels"][3].as_i64()), (Some(1057.0), Some(craft)));
    // the driver may keep a statistic, or all of them
    alone["racer"]["nine"]["fixed"] = json!([3]);
    assert_eq!(now(&alone)["levels"][3], 10);
    alone["racer"]["nine"]["mode"] = json!("hand");
    assert_eq!(now(&alone)["levels"], Value::Null);
    // all of it is in the file of the driver
    r.person.will(Some(r.folder.join("zoe.txt")));
    let saved = r.save(&more, false);
    assert_eq!(saved["dirty"], false);
    let before = now(&more)["sums"].clone();
    let r = r.again(None);
    let opened = r.ask("open", json!({ "path": saved["file"] }));
    assert_eq!(r.ask("portfolio", json!({ "racer": opened["racer"] }))["sums"], before);
}

#[test]
fn a_corrected_name_is_known_the_next_time_and_can_be_forgotten() {
    let r = start(None);
    let card = with_game(&r, "nfs-heat", "PC");
    let text = "Name;Value\nEvents crushed;40\n";
    let as_wins = |rows: &mut Value| { assert_eq!((rows[0]["key"].as_str(), rows[0]["use"].as_bool()), (Some(""), Some(false))); rows[0]["key"] = json!("wins"); rows[0]["use"] = json!(true); };
    let (after, said) = table(&r, &card, "nfs-heat", "a.csv", text, as_wins);
    assert_eq!((entry(&after, "nfs-heat", "wins")["now"]["value"].as_i64(), said["learned"].as_i64()), (Some(40), Some(1)));
    // also after a restart, for another card, and only in this game
    let r = r.again(None);
    let card = with_game(&r, "nfs-heat", "PC");
    let (_, said) = table(&r, &card, "nfs-heat", "b.csv", text, |rows| assert_eq!((rows[0]["key"].as_str(), rows[0]["use"].as_bool()), (Some("wins"), Some(true))));
    assert_eq!(said["learned"], 0);
    assert_eq!(r.ask("taught", json!({ "game": "gran-turismo-7" }))["names"], json!([]));
    let names = r.ask("taught", json!({ "game": "nfs-heat" }))["names"].clone();
    assert_eq!((names[0]["said"].as_str(), names[0]["means"].as_str()), (Some("Events crushed"), Some("Wins")));
    assert_eq!(r.ask("forget-name", json!({ "game": "nfs-heat", "key": names[0]["key"] }))["names"], json!([]));
    table(&r, &card, "nfs-heat", "c.csv", text, |rows| assert_eq!(rows[0]["key"], ""));
}

#[test]
fn a_value_that_landed_under_a_name_of_its_own_can_be_given_to_the_right_statistic() {
    let r = start(None);
    let card = with_game(&r, "nfs-heat", "PC");
    let keep = |rows: &mut Value| rows.as_array_mut().unwrap().iter_mut().for_each(|r| r["use"] = json!(true));
    let (own, _) = table(&r, &card, "nfs-heat", "a.csv", "Name;Value\nEvents crushed;40\nWins;31\nBest crew;Ana's\n", keep);
    let key_of = |label: &str| game(&own, "nfs-heat")["entries"].as_array().unwrap().iter().find(|e| e["label"] == label).unwrap()["key"].clone();
    let after = r.ask("assign", json!({ "racer": own["racer"], "game": "nfs-heat", "entry": key_of("Events crushed"), "stat": "wins" }));
    assert_eq!((after["name"].as_str(), after["learned"].as_i64()), (Some("Wins"), Some(1)));
    // the higher count counts, the other one stays visible beside it, and nothing is there twice
    let wins = entry(&after, "nfs-heat", "wins");
    assert_eq!((wins["now"]["value"].as_i64(), wins["others"][0]["value"].as_i64(), wins["others"].as_array().unwrap().len()), (Some(40), Some(31), 1));
    assert!(!after["racer"].to_string().contains("\"label\":\"Events crushed\""));
    let sum = r.ask("portfolio", json!({ "racer": after["racer"] }));
    assert!(sum["sums"].as_array().unwrap().iter().any(|s| s["id"] == "wins" && s["total"] == 40.0), "{sum}");
    // a name is no number, and the entry stays where it was
    let refused = r.ask("assign", json!({ "racer": own["racer"], "game": "nfs-heat", "entry": key_of("Best crew"), "stat": "wins" }));
    assert!(refused["error"].as_str().unwrap().contains("does not fit"));
    r.ask("forget-name", json!({ "game": "nfs-heat", "key": r.ask("taught", json!({ "game": "nfs-heat" }))["names"][0]["key"] }));
}

#[test]
fn another_value_can_be_chosen_when_sources_disagree() {
    let r = start(None);
    let card = with_game(&r, "nfs-heat", "PC");
    let (one, _) = table(&r, &card, "nfs-heat", "a.csv", "Name;Value\nWins;40\n", |_| ());
    let (two, _) = table(&r, &one, "nfs-heat", "b.csv", "Name;Value\nWins;31\n", |rows| assert_eq!((rows[0]["state"].as_str(), rows[0]["use"].as_bool()), (Some("differs"), Some(false))));
    let wins = entry(&two, "nfs-heat", "wins");
    assert_eq!((wins["now"]["value"].as_i64(), wins["others"][0]["value"].as_i64()), (Some(40), Some(31)));
    let after = r.ask("choose", json!({ "racer": two["racer"], "game": "nfs-heat", "entry": "wins", "n": 0 }));
    let wins = entry(&after, "nfs-heat", "wins");
    assert_eq!((wins["now"]["value"].as_i64(), wins["now"]["checked"].as_bool(), wins["others"][0]["value"].as_i64(), wins["others"][0]["declined"].as_bool()), (Some(31), Some(true), Some(40), Some(true)));
    // the value that was turned down does not win again when its file is read once more
    let (again, _) = table(&r, &json!({ "racer": after["racer"], "profile": card["profile"], "view": card["view"] }), "nfs-heat", "a.csv", "Name;Value\nWins;40\n", |rows| assert_eq!(rows[0]["state"], "older"));
    assert_eq!(entry(&again, "nfs-heat", "wins")["now"]["value"], 31);
    assert!(r.ask("choose", json!({ "racer": two["racer"], "game": "nfs-heat", "entry": "gone", "n": 0 }))["error"].is_string());
}

#[test]
fn a_folder_with_results_asks_who_the_person_is() {
    let r = start(None);
    let card = with_game(&r, "assetto-corsa", "PC");
    let folder = r.folder.join("out");
    fs::create_dir_all(&folder).unwrap();
    assert!(r.ask("from-folder", json!({ "game": "assetto-corsa", "reader": "ac-results", "place": folder }))["error"].as_str().unwrap().starts_with("Nothing to import"));
    let race = json!({ "track": "monza", "players": [{ "name": "Zoë", "car": "ks_ferrari_488_gt3" }, { "name": "Max", "car": "bmw_m3" }], "sessions": [{ "name": "Quick Race", "type": 3, "lapsCount": 2, "raceResult": [0, 1], "laps": [{ "lap": 0, "car": 0, "time": 101234 }, { "lap": 1, "car": 0, "time": 100034 }, { "lap": 0, "car": 1, "time": 103000 }, { "lap": 1, "car": 1, "time": 102000 }], "lapstotal": [2, 2], "bestLaps": [{ "car": 0, "time": 100034, "lap": 1 }] }] });
    let result = folder.join("race_out.json");
    fs::write(&result, race.to_string()).unwrap();
    fs::write(folder.join("broken.json"), "{").unwrap();
    let before = fs::metadata(&result).unwrap().modified().unwrap();
    r.person.will(Some(folder.clone()));
    let place = r.ask("pick-folder", json!({}))["path"].clone();
    let found = r.ask("from-folder", json!({ "game": "assetto-corsa", "reader": "ac-results", "place": place }));
    assert_eq!((found["read"].as_i64(), found["refused"].as_i64(), found["haul"].is_null()), (Some(1), Some(1), true), "{found}");
    let me: Vec<&Value> = found["people"].as_array().unwrap().iter().filter(|p| p["name"] == "Zoë").map(|p| &p["id"]).collect();
    let haul = r.ask("from-people", json!({ "scan": found["scan"], "who": me }))["haul"].clone();
    // a list that is no longer the last one is refused, so that nobody's names are mixed up
    r.ask("from-folder", json!({ "game": "assetto-corsa", "reader": "ac-results", "place": place }));
    assert!(r.ask("from-people", json!({ "scan": found["scan"], "who": me }))["error"].as_str().unwrap().contains("read again"));
    assert!(haul["notes"].as_array().unwrap().iter().any(|n| n.as_str().unwrap().contains("One file could not be read")));
    let after = import(&r, &card, "assetto-corsa", &haul, |_| ());
    assert_eq!((entry(&after, "assetto-corsa", "races")["now"]["value"].as_i64(), entry(&after, "assetto-corsa", "wins")["now"]["value"].as_i64()), (Some(1), Some(1)));
    assert_eq!(entry(&after, "assetto-corsa", "wins")["now"]["checked"], true);
    // only read, never touched
    assert_eq!((fs::read_to_string(&result).unwrap(), fs::metadata(&result).unwrap().modified().unwrap()), (race.to_string(), before));
}

#[test]
fn a_screenshot_is_read_on_this_pc_and_nothing_is_made_up() {
    let r = start(None);
    if !r.ask("methods", json!({ "game": "gran-turismo-7" }))["pictures"].as_bool().unwrap() { return eprintln!("skipped: this Windows has no text recognition"); }
    stand_in();
    heard();
    let picture = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/pictures/statistics.png");
    let card = with_game(&r, "gran-turismo-7", "PlayStation");
    let haul = r.ask("from-picture", json!({ "game": "gran-turismo-7", "path": picture, "n": 0 }))["haul"].clone();
    assert_eq!(haul["source"]["kind"], "picture");
    let truth = json!({ "races": 1284, "wins": 97, "podiums": 312, "poles": 41, "fastest-laps": 56, "distance": 24816.5, "vehicles": 204, "money": 12450300 });
    let mut certain = 0;
    for f in haul["findings"].as_array().unwrap() {
        if let Some(t) = f["stat"].as_str().and_then(|s| truth.get(s)) { if f["sure"].as_i64() >= Some(80) { assert_eq!(&f["value"], t, "{f}"); certain += 1; } assert!(f["spot"][1].as_array().unwrap().iter().all(|n| (0.0..=1.0).contains(&n.as_f64().unwrap()))); }
    }
    assert!(certain >= 5, "{haul}");
    // a value corrected in the review counts as checked, an untouched one does not
    let after = import(&r, &card, "gran-turismo-7", &haul, |rows| for x in rows.as_array_mut().unwrap() { if x["key"] == "wins" { x["value"] = json!(98); x["checked"] = json!(true); } });
    let (wins, races) = (entry(&after, "gran-turismo-7", "wins")["now"].clone(), entry(&after, "gran-turismo-7", "races")["now"].clone());
    assert_eq!((wins["value"].as_i64(), wins["checked"].as_bool(), races["checked"].as_bool()), (Some(98), Some(true), Some(false)));
    assert_eq!(wins["file"].as_str(), picture.to_str());
    assert!(heard().is_empty(), "nothing went anywhere");
    for (name, text) in [("no.png", "x"), ("empty.jpg", "")] { fs::write(r.folder.join(name), text).unwrap(); assert!(r.ask("from-picture", json!({ "game": "gran-turismo-7", "path": r.folder.join(name) }))["error"].as_str().unwrap().starts_with(name)); }
    assert!(r.ask("from-picture", json!({ "game": "gran-turismo-7", "path": r"\\stranger.invalid\a.png" }))["error"].as_str().unwrap().contains("another computer"));
}

#[test]
fn services_can_be_switched_connected_and_disconnected_one_by_one() {
    let r = start(None);
    stand_in();
    heard();
    let state = |v: &Value, id: &str| v["services"].as_array().unwrap().iter().find(|s| s["id"] == id).unwrap()["state"].as_str().unwrap().to_string();
    let card = with_game(&r, "iracing", "PC");
    let first = r.ask("services", json!({}));
    assert_eq!((state(&first, "garage61"), state(&first, "steam"), first["ai"]["state"].as_str()), ("disabled".into(), "disabled".into(), Some("disabled")));
    assert!(r.ask("from-service", json!({ "service": "garage61", "game": "iracing" }))["error"].as_str().unwrap().contains("switched off"));
    let on = r.ask("service-switch", json!({ "id": "garage61", "on": true }));
    assert_eq!((state(&on, "garage61"), state(&on, "steam")), ("not-connected".into(), "disabled".into()));
    assert!(heard().is_empty(), "switching on sends nothing");
    for (key, says) in [("", "Paste"), ("wrong-key", "not accepted"), ("poor-key", "may not read"), ("busy-key", "wait 7 seconds"), ("elsewhere-key", "another address"), ("page-key", "not understood")] {
        let e = r.ask("service-connect", json!({ "id": "garage61", "key": key }))["error"].as_str().unwrap().to_string();
        assert!(e.contains(says) && !e.contains("SECRET") && !e.contains("key\"") , "{key}: {e}");
    }
    assert_eq!(state(&r.ask("services", json!({})), "garage61"), "not-connected");
    let on = r.ask("service-connect", json!({ "id": "garage61", "key": "  g61-good  " }));
    assert_eq!((state(&on, "garage61"), on["services"][0]["account"].as_str()), ("connected".into(), Some("Zoë R")));
    assert!(heard().iter().all(|(_, head, _)| head.contains("authorization: bearer ") && head.contains("user-agent: statracers/")));
    let haul = r.ask("from-service", json!({ "service": "garage61", "game": "iracing" }))["haul"].clone();
    let after = import(&r, &card, "iracing", &haul, |_| ());
    assert_eq!((entry(&after, "iracing", "irating-formula-car")["now"]["value"].as_i64(), entry(&after, "iracing", "clean-laps")["now"]["value"].as_i64()), (Some(3127), Some(31)));
    assert_eq!((entry(&after, "iracing", "favourite-track")["now"]["value"].as_str(), entry(&after, "iracing", "laps")["now"]["source"]["name"].as_str()), (Some("Suzuka GP"), Some("Garage 61")));
    // a second service beside it, with its own key
    r.ask("service-switch", json!({ "id": "steam", "on": true }));
    assert!(r.ask("service-connect", json!({ "id": "steam", "key": "st-good", "extra": "nobody" }))["error"].as_str().unwrap().contains("no profile"));
    let on = r.ask("service-connect", json!({ "id": "steam", "key": "st-good", "extra": "https://steamcommunity.com/id/zoe r/" }));
    assert_eq!((state(&on, "steam"), state(&on, "garage61")), ("connected".into(), "connected".into()));
    let played = r.ask("from-service", json!({ "service": "steam", "game": "iracing" }))["haul"].clone();
    assert_eq!((played["findings"][0]["stat"].as_str(), played["findings"][0]["value"].as_i64(), played["findings"].as_array().unwrap().len()), (Some("playtime"), Some(5400), 1));
    // it stays connected after a restart, and the keys stand in no file
    let r = r.again(None);
    assert_eq!(state(&r.ask("services", json!({})), "garage61"), "connected");
    for f in fs::read_dir(r.folder.join("Roaming/StatRacers")).unwrap().flatten() { let t = fs::read_to_string(f.path()).unwrap_or_default(); assert!(!t.contains("g61-good") && !t.contains("st-good"), "{:?}", f.path()); }
    let off = r.ask("service-disconnect", json!({ "id": "garage61" }));
    assert_eq!((state(&off, "garage61"), state(&off, "steam")), ("not-connected".into(), "connected".into()));
    assert!(r.ask("from-service", json!({ "service": "garage61", "game": "iracing" }))["error"].as_str().unwrap().contains("not connected"));
    r.ask("service-page", json!({ "id": "garage61" }));
    assert_eq!(r.person.asked(), ["https://garage61.net/developer/applications"]);
}

#[test]
fn a_service_that_fails_later_shows_it_and_breaks_nothing() {
    let r = start(None);
    stand_in();
    r.ask("service-connect", json!({ "id": "garage61", "key": "g61-good" }));
    let card = with_game(&r, "iracing", "PC");
    for (key, state, says) in [("wrong", "key-needed", "not accepted"), ("busy", "trouble", "wait 7"), ("good", "connected", "")] {
        assert!(statracers::online::keys::save("garage61", "garage61", key));
        let got = r.ask("from-service", json!({ "service": "garage61", "game": "iracing" }));
        assert!(got["error"].as_str().unwrap_or_default().contains(says));
        let now = r.ask("services", json!({}))["services"][0].clone();
        assert_eq!((now["state"].as_str(), now["trouble"].as_str().unwrap().contains(says)), (Some(state), true));
    }
    // everything else works all the time
    r.person.will(Some(r.folder.join("a.txt")));
    assert_eq!(r.save(&card, false)["dirty"], false);
}

#[test]
fn a_picture_goes_to_an_ai_only_when_the_person_says_so() {
    let r = start(None);
    let here = stand_in();
    let picture = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/pictures/statistics.png");
    let send = || r.ask("from-picture", json!({ "game": "gran-turismo-7", "path": picture, "send": true }));
    assert!(send()["error"].as_str().unwrap().contains("not connected"));
    assert!(r.ask("ai-connect", json!({ "provider": "claude", "key": "" }))["error"].is_string());
    assert!(r.ask("ai-connect", json!({ "provider": "claude", "key": "wrong" }))["error"].as_str().unwrap().contains("not accepted"));
    let ai = r.ask("ai-connect", json!({ "provider": "claude", "model": "claude-haiku-5-5", "key": "ai-good" }))["ai"].clone();
    assert_eq!((ai["state"].as_str(), ai["model"].as_str(), ai["receiver"].as_str(), ai["hasKey"].as_bool()), (Some("connected"), Some("claude-haiku-5-5"), Some("Anthropic (Claude)"), Some(true)));
    heard();
    let got = send()["haul"].clone();
    let asked = heard();
    assert_eq!((asked.len(), got["source"].clone(), got["findings"][0]["value"].as_i64()), (1, json!({ "kind": "ai", "name": "Anthropic (Claude)" }), Some(1284)));
    assert!(asked[0].1.contains("x-api-key: ai-good") && asked[0].1.contains("anthropic-version: 2026-10-21"));
    // neither the file's name nor the driver travels along
    assert!(!asked[0].2.contains("statistics.png") && !asked[0].2.contains("Zoë"));
    assert!(statracers::online::keys::save("ai", "Anthropic (Claude)", "ai-declines"));
    assert!(send()["error"].as_str().unwrap().contains("declined"));
    // a key that was given for someone else stays here, whatever the settings say
    assert!(statracers::online::keys::save("ai", "example.com", "ai-good"));
    heard();
    assert!(send()["error"].as_str().unwrap().contains("not connected") && heard().is_empty());
    // a program on this PC needs no key, and the old key does not go along to it
    let bad = |a: &str, m: &str| r.ask("ai-connect", json!({ "provider": "compatible", "address": a, "model": m }))["error"].as_str().unwrap().to_string();
    assert!(bad("http://example.com/v1", "seer").contains("https://") && bad(&format!("{here}/own/v1"), "").contains("model") && bad(&format!("{here}/own/v1"), "blind").contains("no model called blind"));
    heard();
    let ai = r.ask("ai-connect", json!({ "provider": "compatible", "address": format!("{here}/own/v1/"), "model": "seer" }))["ai"].clone();
    assert_eq!((ai["state"].as_str(), ai["local"].as_bool(), ai["hasKey"].as_bool()), (Some("connected"), Some(true), Some(false)));
    assert_eq!(send()["haul"]["findings"][0]["value"], 97);
    assert!(heard().iter().all(|(_, head, _)| !head.contains("ai-")));
    assert!(r.ask("service-switch", json!({ "id": "ai", "on": false }))["ai"]["state"] == "disabled" && send()["error"].is_string());
}

#[test]
fn typed_values_are_understood() {
    let r = start(None);
    let value = |kind: &str, text: &str| r.ask("value", json!({ "kind": kind, "text": text }));
    assert_eq!((value("count", "1,284")["value"].clone(), value("lap", "1:47.329")["value"].clone(), value("duration", "312h 5m")["value"].clone()), (json!(1284), json!(107.329), json!(1_123_500)));
    assert_eq!((value("speed", "250 mph"), value("count", "lots")), (json!({ "kind": "speed", "value": 250, "unit": "mph" }), json!({})));
    // as the interface shows them, so that a value can be corrected in place
    for (kind, text, v) in [("duration", "312 h 45 min", 1_125_900.0), ("duration", "45 min", 2700.0), ("duration", "30 s", 30.0), ("place", "1st", 1.0), ("place", "22nd", 22.0), ("lap", "58.221", 58.221), ("money", "Cr. 12,450,300", 12_450_300.0), ("distance", "24,816.5 km", 24816.5), ("percent", "88%", 88.0), ("number", "3.42", 3.42), ("level", "50", 50.0)] {
        assert_eq!(value(kind, text)["value"].as_f64(), Some(v), "{kind} {text}");
    }
    // something of the person's own says itself what it is
    let guess = |text: &str| r.ask("value", json!({ "text": text }));
    assert_eq!((guess("1:47.329")["kind"].clone(), guess("88 %")["kind"].clone(), guess("Porsche 911")["value"].clone(), guess("250 mph")["unit"].clone()), (json!("lap"), json!("percent"), json!("Porsche 911"), json!("mph")));
}

/// A card of 2.2.0 whose games set the statistics. Whoever opens it finds the numbers of the games, not a dash that is locked,
/// and what 2.2.0 needs to go on with the card stays in its files.
#[test]
fn a_card_that_followed_its_games_before_2_2_5_follows_them_at_once() {
    let r = start(None);
    let (file, games) = (r.folder.join("Zoe.txt"), r.folder.join("Zoe.games.json"));
    fs::write(&file, "Driver Name=Zoe\nBraking=16\nOvertaking=14\nConsistency=12\nAdaptability=13\nDrifting=6\n").unwrap();
    let levels = json!({ "mode": "games", "own": [16, 9, 7, 5, 9, 13, 6, 11, 20], "fixed": [4] });
    let typed = |k: &str, v: i64| json!({ "key": k, "now": { "value": v, "source": { "kind": "typed" }, "date": "2026-12-01", "checked": true } });
    fs::write(&games, json!({ "version": 1, "games": [{ "key": "iracing", "game": "iracing", "platform": "PC", "entries": [typed("races", 300), typed("wins", 12), typed("podiums", 45)] }], "levels": levels }).to_string()).unwrap();
    let card = r.ask("open", json!({ "path": file }));
    let all = r.ask("portfolio", json!({ "racer": card["racer"] }));
    assert!(card["profile"]["level"][3].is_u64() && card["profile"]["level"] == all["levels"], "{} {}", card["profile"]["level"], all["levels"]);
    assert_eq!((&card["carried"], &card["byGames"], &card["dirty"]), (&json!([["Consistency", 45], ["Overtaking", 25], ["Adaptability", 65]]), &json!(1), &json!(false)));
    // saved, it has both: the new nine, and the former ones with who set them
    let kept = |f: &Path| serde_json::from_str::<Value>(&fs::read_to_string(f).unwrap()).unwrap();
    r.save(&r.edit(&card, json!({ "age": "30" })), false);
    assert_eq!((kept(&games)["levels"].clone(), kept(&games)["nine"]["own"][2].as_i64()), (levels, Some(45)));
    let again = r.ask("open", json!({ "path": file }));
    assert_eq!((again["carried"].is_null(), &again["profile"]["level"], again["racer"]["nine"]["fixed"].clone()), (true, &card["profile"]["level"], json!([2])));
    // a later file is not worked out anew: its own numbers count once there are any
    let text = fs::read_to_string(&file).unwrap().replace(&format!("Racecraft Rating={}", card["profile"]["level"][3]), "Racecraft Rating=7");
    fs::write(&file, text).unwrap();
    assert_eq!(r.ask("open", json!({ "path": file }))["profile"]["level"][3], 7);
}
