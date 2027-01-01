//! Linked accounts: checking them again, refreshing all their games in one go, signing out, and the drivers that are remembered.
//! Everything goes to a stand-in on this PC.
#![cfg(windows)]
mod common;
use common::{start, Room};
use serde_json::{json, Value};
use statracers::online::keys;
use std::{fs, io::{BufRead, BufReader, Read, Write}, net::TcpListener, path::Path, sync::{Mutex, OnceLock}};

type Said = (u16, Value, &'static str);
/// How a test wants a request answered; nothing means as always.
type Special = Box<dyn Fn(&str, &str) -> Option<Said> + Send>;
static SPECIAL: Mutex<Option<Special>> = Mutex::new(None);
/// The addresses that were asked, and everything that was sent with them.
static HEARD: Mutex<Vec<(String, String)>> = Mutex::new(vec![]);

fn heard() -> Vec<String> { std::mem::take(&mut *HEARD.lock().unwrap()).into_iter().map(|(path, _)| path).collect() }
fn answers(f: impl Fn(&str, &str) -> Option<Said> + Send + 'static) { *SPECIAL.lock().unwrap_or_else(|e| e.into_inner()) = Some(Box::new(f)); }

/// A fresh program that talks to the stand-in, which answers as always again.
fn ready() -> Room {
    static RUNNING: OnceLock<()> = OnceLock::new();
    let r = start(None);
    RUNNING.get_or_init(|| {
        let server = TcpListener::bind("127.0.0.1:0").unwrap();
        statracers::online::stand_in(&format!("http://{}", server.local_addr().unwrap()));
        std::thread::spawn(move || for stream in server.incoming().flatten() { serve(stream); });
    });
    *SPECIAL.lock().unwrap_or_else(|e| e.into_inner()) = None;
    heard();
    r
}

fn serve(mut stream: std::net::TcpStream) {
    let mut r = BufReader::new(stream.try_clone().unwrap());
    let (mut first, mut head) = (String::new(), String::new());
    if r.read_line(&mut first).unwrap_or(0) == 0 { return; }
    loop { let mut l = String::new(); if r.read_line(&mut l).unwrap_or(0) == 0 || l.trim().is_empty() { break; } head += &l.to_lowercase(); }
    let n = head.lines().find_map(|l| l.strip_prefix("content-length:")).and_then(|n| n.trim().parse().ok()).unwrap_or(0);
    let mut body = vec![0; n];
    let _ = r.read_exact(&mut body);
    let path = first.split(' ').nth(1).unwrap_or_default().to_string();
    HEARD.lock().unwrap().push((path.clone(), format!("{first}{head}{}", String::from_utf8_lossy(&body))));
    let special = SPECIAL.lock().unwrap_or_else(|e| e.into_inner()).as_ref().and_then(|f| f(&path, &head));
    let (status, v, more) = special.unwrap_or_else(|| usual(&path, &head));
    let text = v.to_string();
    let _ = write!(stream, "HTTP/1.1 {status} X\r\nContent-Type: application/json\r\nConnection: close\r\n{more}Content-Length: {}\r\n\r\n{text}", text.len());
}

fn usual(path: &str, head: &str) -> Said {
    if head.contains("wrong") { return (401, json!({ "message": "SECRET words" }), ""); }
    let v = match path.split('?').next().unwrap_or_default() {
        "/garage61/me" => json!({ "slug": "zoe-r", "nickName": "Zoë", "apiPermissions": ["driving_data"] }),
        "/garage61/me/accounts" => json!({ "items": [{ "platform": "iracing", "ratings": [{ "category": "Formula Car", "type": "iRating", "rating": 3127 }] }] }),
        "/garage61/me/statistics" => json!({ "drivingStatistics": [] }),
        "/steam/ISteamUser/ResolveVanityURL/v1/" => json!({ "response": { "success": 1, "steamid": if path.contains("max") { "76561197960265999" } else { "76561197960265738" } } }),
        "/steam/ISteamUser/GetPlayerSummaries/v2/" => json!({ "response": { "players": [{ "personaname": if path.contains("265999") { "Max" } else { "Zoë" } }] } }),
        "/steam/IPlayerService/GetOwnedGames/v1/" => json!({ "response": { "game_count": 1, "games": [{ "appid": 1551360, "playtime_forever": 90 }] } }),
        "/steam/ISteamUserStats/GetPlayerAchievements/v1/" => return (400, json!({}), ""),
        "/xbox/v2/account" => json!({ "code": 200, "content": { "profileUsers": [{ "id": "2533270000000001", "settings": [{ "id": "Gamertag", "value": "Zoë R" }] }] } }),
        "/xbox/v2/titles" => json!({ "code": 200, "content": { "titles": [{ "titleId": "2030093255", "name": "Forza Horizon 5", "achievement": { "currentAchievements": 41, "currentGamerscore": 720, "totalGamerscore": 1600 } }] } }),
        "/xbox/v2/player/stats" => json!({ "code": 200, "content": { "statlistscollection": [{ "stats": [{ "name": "MinutesPlayed", "value": "1220" }] }] } }),
        "/claude/v1/models" => json!({ "data": [{ "id": "claude-opus-5-6" }] }),
        _ => return (404, json!({}), ""),
    };
    (200, v, "")
}

fn service(v: &Value, id: &str) -> Value { v["services"].as_array().unwrap().iter().find(|s| s["id"] == id).unwrap().clone() }
fn state(v: &Value, id: &str) -> String { service(v, id)["state"].as_str().unwrap().into() }
fn error(v: &Value) -> String { v["error"].as_str().unwrap_or_default().into() }
fn connect(r: &Room, id: &str, key: &str, extra: &str) -> Value { r.ask("service-connect", json!({ "id": id, "key": key, "extra": extra })) }
/// Everything the program has written into its settings folder.
fn written(r: &Room) -> String { fs::read_dir(r.folder.join("Roaming/StatRacers")).into_iter().flatten().flatten().map(|f| fs::read_to_string(f.path()).unwrap_or_default()).collect() }
fn games(list: Value) -> Value { json!({ "games": list }) }
fn value(racer: &Value, game: &str, key: &str) -> Value { racer["games"].as_array().unwrap().iter().find(|g| g["key"] == game).unwrap()["entries"].as_array().into_iter().flatten().find(|e| e["key"] == key).map(|e| e["now"].clone()).unwrap_or_default() }

#[test]
fn a_connection_is_checked_again_and_keeps_what_was_set() {
    let r = ready();
    assert!(error(&r.ask("service-refresh", json!({ "id": "steam" }))).contains("switched off"));
    assert_eq!((state(&connect(&r, "steam", "st-good", "zoe"), "steam"), service(&r.ask("services", json!({})), "steam")["account"].as_str()), ("connected".into(), Some("Zoë")));
    // the name there has changed since
    answers(|path, _| path.contains("PlayerSummaries").then(|| (200, json!({ "response": { "players": [{ "personaname": "Zoë the second" }] } }), "")));
    let now = r.ask("service-refresh", json!({ "id": "steam" }));
    assert_eq!((state(&now, "steam"), service(&now, "steam")["account"].as_str(), now["trouble"].is_null()), ("connected".into(), Some("Zoë the second"), true));
    // not to be reached, then asked to wait: the key is not to blame
    answers(|_, _| Some((503, json!({}), "")));
    let now = r.ask("service-refresh", json!({ "id": "steam" }));
    assert_eq!((state(&now, "steam"), now["trouble"]["kind"].as_str()), ("offline".into(), Some("offline")));
    answers(|_, _| Some((429, json!({}), "Retry-After: 7\r\n")));
    let now = r.ask("service-refresh", json!({ "id": "steam" }));
    assert_eq!((state(&now, "steam"), now["trouble"]["kind"].as_str(), now["trouble"]["wait"].as_i64()), ("trouble".into(), Some("wait"), Some(7)));
    // refused: the account stays known, and a new key alone is enough
    answers(|_, _| Some((401, json!({ "message": "SECRET words" }), "")));
    let now = r.ask("service-refresh", json!({ "id": "steam" }));
    assert_eq!((state(&now, "steam"), service(&now, "steam")["account"].as_str(), now["trouble"]["kind"].as_str()), ("key-needed".into(), Some("Zoë the second"), Some("key")));
    assert!(!now.to_string().contains("SECRET"));
    *SPECIAL.lock().unwrap() = None;
    heard();
    let now = connect(&r, "steam", "st-new", "");
    assert_eq!((state(&now, "steam"), service(&now, "steam")["account"].as_str()), ("connected".into(), Some("Zoë")));
    assert!(heard().iter().all(|p| !p.contains("ResolveVanityURL")), "the profile is known by its number");
    let r = r.again(None);
    assert_eq!(state(&r.ask("services", json!({})), "steam"), "connected");
}

#[test]
fn signing_out_keeps_everything_else_and_no_late_answer_undoes_it() {
    let r = ready();
    connect(&r, "steam", "st-good", "zoe");
    connect(&r, "garage61", "g61-good", "");
    // the person signs out while the answer is still on its way
    answers(|path, _| { if path.contains("garage61") { keys::forget("garage61"); } path.contains("garage61").then(|| (401, json!({}), "")) });
    let now = r.ask("service-refresh", json!({ "id": "garage61" }));
    assert_eq!((state(&now, "garage61"), service(&now, "garage61")["trouble"].as_str()), ("not-connected".into(), Some("")));
    let now = r.ask("service-disconnect", json!({ "id": "garage61" }));
    assert_eq!((state(&now, "garage61"), service(&now, "garage61")["account"].as_str(), service(&now, "garage61")["hasKey"].as_bool(), state(&now, "steam")), ("not-connected".into(), Some(""), Some(false), "connected".into()));
    let now = r.ask("service-switch", json!({ "id": "steam", "on": false }));
    assert_eq!((state(&now, "steam"), service(&now, "steam")["hasKey"].as_bool()), ("disabled".into(), Some(true)));
}

#[test]
fn a_name_from_a_service_is_one_short_line() {
    let r = ready();
    let long = format!("<b>Zoë</b>\r\n\u{202e}gnp {}", "W".repeat(500));
    answers(move |path, _| if path.contains("GetPlayerSummaries") { Some((200, json!({ "response": { "players": [{ "personaname": long }] } }), "")) } else if path.ends_with("/me") { Some((200, json!({ "firstName": long, "lastName": "R", "apiPermissions": ["driving_data"] }), "")) } else { None });
    for (id, key, extra) in [("steam", "st-good", "zoe"), ("garage61", "g61-good", "")] {
        let name = service(&connect(&r, id, key, extra), id)["account"].as_str().unwrap().to_string();
        assert!(name.starts_with("<b>Zoë</b>gnp W") && name.chars().count() == 40, "{name}");
    }
}

/// Two windows of StatRacers: what is connected or switched in one is not undone by the other, which started before.
#[test]
fn two_open_programs_do_not_undo_each_others_accounts() {
    let r = ready();
    connect(&r, "steam", "st-good", "zoe");
    let other = statracers::api::Api::new(common::Pretend::default(), None);
    connect(&r, "garage61", "g61-good", "");
    let there = |call: &str, body: Value| -> Value { serde_json::from_slice(&other.handle(call, body.to_string().as_bytes()).body).unwrap() };
    let now = there("service-switch", json!({ "id": "steam", "on": false }));
    assert_eq!((state(&now, "garage61"), state(&now, "steam")), ("connected".into(), "disabled".into()));
    let now = r.ask("services", json!({}));
    assert_eq!((state(&now, "garage61"), state(&now, "steam")), ("connected".into(), "disabled".into()));
    // a file that cannot be read is no reason to forget what is known
    fs::write(r.folder.join("Roaming/StatRacers/connections.json"), "{ damaged").unwrap();
    assert_eq!(state(&r.ask("service-switch", json!({ "id": "steam", "on": true })), "garage61"), "connected");
    assert_eq!(state(&there("services", json!({})), "steam"), "connected");
}

#[test]
fn a_key_never_gets_anywhere_but_into_its_header() {
    let r = ready();
    for bad in ["st good", "st\ngood", "schlüssel", &"x".repeat(1200)] { assert!(error(&connect(&r, "steam", bad, "zoe")).contains("does not look like a key")); }
    // pasted into the wrong box, it would have become part of an address
    for (key, extra) in [("0123456789abcdef0123456789ABCDEF", "0123456789abcdef0123456789abcdef"), ("st-good", "ST-GOOD"), ("st-good", "0123456789abcdef0123456789abcdef")] { let e = error(&connect(&r, "steam", key, extra)); assert!(e.contains("other box") && !e.to_lowercase().contains(&extra.to_lowercase()), "{e}"); }
    let ai = |address: &str, model: &str, key: &str| error(&r.ask("ai-connect", json!({ "provider": "compatible", "address": address, "model": model, "key": key })));
    assert!(ai("https://example.com/v1?key=abc", "seer", "").contains("question mark") && ai("https://example.com/ai-secret/v1", "seer", "ai-secret").contains("own box") && ai("https://example.com/v1", "ai-secret", "ai-secret").contains("own box"));
    assert!(heard().is_empty(), "nothing of this was sent");
    assert!(error(&connect(&r, "garage61", "wrong-key", "")).contains("not accepted"));
    assert!(keys::load("garage61").is_none() && !written(&r).contains("wrong-key"));
    connect(&r, "steam", "st-good", "zoe");
    let all = r.ask("services", json!({})).to_string();
    assert!(!all.contains("st-good") && !written(&r).contains("st-good"));
    for (path, sent) in HEARD.lock().unwrap().iter() { assert!(!path.contains("st-good") && (sent.contains("x-webapi-key: st-good") || path.contains("garage61")), "{path}"); }
}

#[test]
fn asking_about_many_games_waits_and_goes_on_as_it_should() {
    let r = ready();
    connect(&r, "xbox", "xb-good", "");
    connect(&r, "steam", "st-good", "zoe");
    let ask = |service: &str, game: &str, run: u64| r.ask("refresh-ask", json!({ "service": service, "game": game, "run": run }));
    heard();
    // the list of all titles is fetched once in a run, and anew in the next one
    assert_eq!(ask("xbox", "forza-horizon-5", 1)["haul"]["findings"].as_array().unwrap().len(), 2);
    assert!(ask("xbox", "nfs-undercover", 1)["haul"]["findings"].as_array().unwrap().is_empty());
    assert_eq!(heard().iter().filter(|p| p.ends_with("/titles")).count(), 1);
    ask("xbox", "forza-horizon-5", 2);
    assert_eq!(heard().iter().filter(|p| p.ends_with("/titles")).count(), 1);
    // part of it came, and then the service had enough: that is not lost, and the interface knows how long to wait
    answers(|path, _| path.ends_with("/stats").then(|| (429, json!({ "retryAfter": 3600 }), "")));
    let got = ask("xbox", "forza-horizon-5", 2);
    assert_eq!((got["haul"]["findings"].as_array().unwrap().len(), got["trouble"]["kind"].as_str(), got["trouble"]["wait"].as_i64()), (1, Some("wait"), Some(3600)));
    answers(|path, _| path.contains("Achievements").then(|| (429, json!({}), "Retry-After: 3\r\n")));
    assert_eq!(ask("steam", "forza-horizon-5", 2)["trouble"]["wait"].as_i64(), Some(3));
    // Steam's list serves the whole run too. Hidden games are not "none", and refusing is not the same as having nothing
    answers(|path, _| path.contains("GetOwnedGames").then(|| (200, json!({ "response": {} }), "")));
    assert_eq!(ask("steam", "forza-horizon-5", 2)["haul"]["findings"].as_array().unwrap().len(), 1);
    let got = ask("steam", "forza-horizon-5", 3);
    assert_eq!((got["haul"]["findings"].as_array().unwrap().len(), got["trouble"]["kind"].as_str()), (0, Some("other")));
    assert!(got["trouble"]["text"].as_str().unwrap().contains("public"));
    r.ask("service-disconnect", json!({ "id": "steam" }));
    assert_eq!(ask("steam", "forza-horizon-5", 2)["trouble"]["kind"], "key");
}

#[test]
fn one_step_takes_over_what_moved_on_in_all_games() {
    let r = ready();
    connect(&r, "xbox", "xb-good", "");
    let xbox = json!({ "kind": "service", "name": "Xbox (through OpenXBL)" });
    let racer = games(json!([
        { "key": "fh5", "game": "forza-horizon-5", "platform": "Xbox", "entries": [{ "key": "achievements", "now": { "value": 40, "source": xbox, "date": "2026-01-02", "checked": true } }, { "key": "playtime", "now": { "value": 90000, "unit": "s", "source": { "kind": "typed" }, "date": "2026-01-02", "checked": true } }] },
        { "key": "u", "game": "nfs-undercover", "platform": "Xbox" }]));
    let asks = r.ask("refresh-plan", json!({ "racer": racer, "services": ["xbox"] }))["asks"].clone();
    assert_eq!(asks.as_array().unwrap().iter().map(|a| a["game"].as_str().unwrap()).collect::<Vec<_>>(), ["forza-horizon-5", "nfs-undercover"]);
    let hauls: Vec<Value> = asks.as_array().unwrap().iter().map(|a| json!({ "game": a["keys"][0], "haul": r.ask("refresh-ask", json!({ "service": "xbox", "game": a["game"], "run": 1 }))["haul"] })).collect();
    let done = r.ask("refresh-take", json!({ "racer": racer, "hauls": hauls, "levels": [1, 2, 3, 4, 5, 6, 7, 8, 9] }));
    assert_eq!(done["games"], json!([{ "n": 0, "game": "fh5", "service": xbox["name"], "taken": 1, "look": 1, "left": 0, "found": 2, "new": false }, { "n": 1, "game": "u", "service": xbox["name"], "taken": 0, "look": 0, "left": 0, "found": 0, "new": false }]));
    let after = &done["racer"];
    assert_eq!((value(after, "fh5", "achievements")["value"].as_i64(), value(after, "fh5", "playtime")["value"].as_i64()), (Some(41), Some(90000)));
    // the review for the rest still has something to decide
    let rows = r.ask("review", json!({ "racer": after, "game": "fh5", "haul": hauls[0]["haul"] }))["rows"].clone();
    assert_eq!(rows.as_array().unwrap().iter().map(|x| (x["key"].as_str().unwrap(), x["state"].as_str().unwrap())).collect::<Vec<_>>(), [("achievements", "same"), ("playtime", "differs")]);
    assert_eq!(done["racer"], r.ask("refresh-take", json!({ "racer": after, "hauls": hauls }))["racer"], "a second time changes nothing");
}

/// Which driver an account is used for, as the interface hears it.
fn used(v: &Value, id: &str) -> (String, String) { let u = service(v, id)["use"].clone(); (u["state"].as_str().unwrap().into(), u["name"].as_str().unwrap().into()) }
fn here() -> (String, String) { ("here".into(), String::new()) }
fn nobody() -> (String, String) { ("none".into(), String::new()) }
fn other(name: &str) -> (String, String) { ("other".into(), name.into()) }
fn mark(v: &Value, name: &str) -> String { v["profiles"].as_array().unwrap().iter().find(|p| p["name"] == name).unwrap()["mark"].as_str().unwrap().into() }
/// A driver with a file of their own.
fn driver(r: &Room, file: &str, name: &str) -> std::path::PathBuf {
    let f = r.folder.join("Drivers").join(file);
    fs::create_dir_all(f.parent().unwrap()).unwrap();
    let card = r.edit(&r.ask("new", json!({})), json!({ "name": name }));
    r.person.will(Some(f.clone()));
    r.save(&card, false);
    f
}

#[test]
fn the_only_driver_gets_the_account_without_a_question() {
    let r = ready();
    // a card that has no file yet, and then gets one
    let card = r.edit(&r.ask("new", json!({})), json!({ "name": "Zoe Field" }));
    assert_eq!(used(&connect(&r, "steam", "st-good", "zoe"), "steam"), here());
    let zoe = r.folder.join("Zoe.txt");
    r.person.will(Some(zoe.clone()));
    r.save(&card, false);
    let now = r.ask("services", json!({}));
    assert_eq!((used(&now, "steam"), now["profiles"].as_array().unwrap().len()), (here(), 1));
    assert_eq!(used(&connect(&r, "xbox", "xb-good", ""), "xbox"), here());
    // the next start begins with an empty card: the accounts wait for their driver
    let r = r.again(None);
    assert_eq!(used(&r.ask("services", json!({})), "steam"), other("Zoe Field"));
    assert!(r.ask("refresh-ask", json!({ "service": "steam", "game": "forza-horizon-5", "run": 1 }))["trouble"]["text"].as_str().unwrap().contains("used for Zoe Field"));
    assert!(error(&r.ask("from-service", json!({ "service": "steam", "game": "forza-horizon-5" }))).contains("used for Zoe Field"));
    r.ask("open", json!({ "path": zoe }));
    let now = r.ask("services", json!({}));
    assert_eq!((used(&now, "steam"), used(&now, "xbox"), used(&now, "garage61")), (here(), here(), nobody()));
    // signing out forgets whose it was, and nobody else's
    r.ask("service-disconnect", json!({ "id": "steam" }));
    let now = r.ask("services", json!({}));
    assert_eq!((used(&now, "steam"), used(&now, "xbox")), (nobody(), here()));
    // the empty card of a start is no driver: an account that is connected now is for the one there is
    let card = r.ask("new", json!({}));
    let now = connect(&r, "steam", "st-good", "zoe");
    assert_eq!((used(&now, "steam"), now["profiles"][0]["fresh"].as_bool()), (other("Zoe Field"), Some(true)));
    // once something stands on it, it is one, and can have the account
    r.edit(&card, json!({ "name": "Max Example" }));
    let now = r.ask("services", json!({}));
    assert_eq!((now["profiles"][0]["name"].as_str(), now["profiles"][0]["fresh"].as_bool()), (Some("Max Example"), Some(false)));
    let mine = now["profiles"][0]["mark"].clone();
    assert_eq!(used(&r.ask("service-use", json!({ "ids": ["steam"], "profile": mine })), "steam"), here());
    // thrown away: nobody's again, so Zoe, the only one, gets it
    r.ask("open", json!({ "path": zoe }));
    assert_eq!(used(&r.ask("services", json!({})), "steam"), here());
}

/// Accounts from before 2.3.0 have no driver. They stay connected, and get one as soon as it is clear which.
#[test]
fn an_account_from_before_finds_its_driver() {
    let r = ready();
    let zoe = driver(&r, "Zoe.txt", "Zoe Field");
    connect(&r, "steam", "st-good", "zoe");
    let file = r.folder.join("Roaming/StatRacers/connections.json");
    let before = || { let mut v: Value = serde_json::from_str(&fs::read_to_string(&file).unwrap()).unwrap(); v["steam"].as_object_mut().unwrap().remove("profile"); fs::write(&file, v.to_string()).unwrap(); };
    before();
    fs::remove_file(r.folder.join("Roaming/StatRacers/profiles.json")).unwrap();
    let r = r.again(None);
    // an empty card is nobody yet
    assert_eq!(used(&r.ask("services", json!({})), "steam"), nobody());
    r.ask("open", json!({ "path": zoe }));
    let now = r.ask("services", json!({}));
    assert_eq!((used(&now, "steam"), state(&now, "steam"), service(&now, "steam")["account"].as_str()), (here(), "connected".into(), Some("Zoë")));
    // with a second driver in the same folder it is not clear, although only one of them was ever opened here
    fs::write(zoe.with_file_name("Max.txt"), fs::read_to_string(&zoe).unwrap().replace("Zoe Field", "Max Example")).unwrap();
    before();
    let now = r.ask("services", json!({}));
    assert_eq!(now["profiles"].as_array().unwrap().iter().map(|p| (p["name"].as_str().unwrap(), p["here"].as_bool().unwrap())).collect::<Vec<_>>(), [("Zoe Field", true), ("Max Example", false)]);
    assert_eq!(used(&now, "steam"), nobody());
}

#[test]
fn with_several_drivers_an_account_goes_where_the_person_says() {
    let r = ready();
    let (zoe, max) = (driver(&r, "Zoe.txt", "Zoe Field"), driver(&r, "Max.txt", "Max Example"));
    let now = connect(&r, "steam", "st-good", "zoe");
    assert_eq!(used(&now, "steam"), nobody(), "Max is on screen, but nobody said that it is his");
    assert_eq!(r.ask("refresh-ask", json!({ "service": "steam", "game": "forza-horizon-5", "run": 1 }))["trouble"]["kind"], "other");
    assert!(error(&r.ask("service-use", json!({ "ids": ["steam"], "profile": "C:/somewhere/else.txt" }))).contains("not there"));
    let now = r.ask("service-use", json!({ "ids": ["steam"], "profile": mark(&now, "Zoe Field") }));
    assert_eq!(used(&now, "steam"), other("Zoe Field"));
    heard();
    for call in ["library", "refresh-ask"] { assert!(r.ask(call, json!({ "service": "steam", "game": "forza-horizon-5", "racer": games(json!([])), "run": 2 }))["trouble"]["text"].as_str().unwrap().contains("Zoe Field"), "{call}"); }
    assert!(heard().is_empty(), "nothing is even asked for the wrong driver");
    // it holds, also after a new start and a new key for the same account
    let r = r.again(None);
    r.ask("open", json!({ "path": zoe }));
    assert_eq!(used(&connect(&r, "steam", "st-new", ""), "steam"), here());
    assert_eq!(r.ask("library", json!({ "service": "steam", "racer": games(json!([])), "run": 3 }))["asks"].as_array().unwrap().len(), 1);
    // changed later without connecting again
    r.ask("open", json!({ "path": max }));
    let now = r.ask("services", json!({}));
    heard();
    let now = r.ask("service-use", json!({ "ids": ["steam"], "profile": mark(&now, "Max Example") }));
    assert_eq!((used(&now, "steam"), heard().len()), (here(), 0));
    // another account is another decision
    assert_eq!(used(&connect(&r, "steam", "st-other", "max"), "steam"), nobody());
    r.ask("service-use", json!({ "ids": ["steam"], "profile": mark(&now, "Max Example") }));
    // a copy under another name is another driver; the one who had the account keeps it
    let copy = r.folder.join("Drivers/Copy.txt");
    r.person.will(Some(copy));
    let card = r.edit(&r.ask("open", json!({ "path": max })), json!({ "name": "Max the second" }));
    r.save(&card, true);
    assert_eq!(used(&r.ask("services", json!({})), "steam"), other("Max Example"));
    // that file is gone: nobody has it any more
    fs::remove_file(&max).unwrap();
    assert_eq!(used(&r.ask("services", json!({})), "steam"), nobody());
}

#[test]
fn a_whole_library_comes_in_one_step_and_only_once() {
    let r = ready();
    for (id, key, extra) in [("steam", "st-good", "zoe"), ("xbox", "xb-good", ""), ("garage61", "g61-good", "")] { connect(&r, id, key, extra); }
    let app = |id: &str| statracers::model::games::registry().game(id).unwrap().steam.unwrap();
    let (f1, heat) = (app("f1-23"), app("nfs-heat"));
    answers(move |path, _| path.contains("GetOwnedGames").then(|| (200, json!({ "response": { "game_count": 4, "games": [{ "appid": f1, "playtime_forever": 90 }, { "appid": heat, "playtime_forever": 0 }, { "appid": 570, "playtime_forever": 5 }, { "appid": 730, "playtime_forever": 5 }] } }), "")));
    let import = |racer: &Value, run: u64| {
        let mut hauls = vec![];
        let mut said = vec![];
        for s in ["garage61", "steam", "xbox"] {
            let l = r.ask("library", json!({ "service": s, "racer": racer, "run": run }));
            for a in l["asks"].as_array().unwrap() {
                let haul = r.ask("refresh-ask", json!({ "service": s, "game": a["game"], "run": run }))["haul"].clone();
                if a["add"].is_object() { hauls.push(json!({ "add": a["add"], "haul": haul })); } else { for k in a["keys"].as_array().unwrap() { hauls.push(json!({ "game": k, "haul": haul })); } }
            }
            said.push(l);
        }
        (r.ask("refresh-take", json!({ "racer": racer, "hauls": hauls })), said)
    };
    heard();
    let (done, said) = import(&games(json!([{ "key": "gt7", "game": "gran-turismo-7", "platform": "PlayStation" }])), 1);
    // each list was asked for once
    let asked = heard();
    assert_eq!((asked.iter().filter(|p| p.contains("GetOwnedGames")).count(), asked.iter().filter(|p| p.ends_with("/titles")).count()), (1, 1));
    assert_eq!((said[1]["idle"].clone(), said[1]["others"].clone()), (json!(["Need for Speed Heat"]), json!(2)));
    let keys = |v: &Value| v["racer"]["games"].as_array().unwrap().iter().map(|g| (g["key"].as_str().unwrap().to_string(), g["platform"].as_str().unwrap().to_string())).collect::<Vec<_>>();
    let all = [("gt7", "PlayStation"), ("iracing", "PC"), ("f1-23", "PC"), ("forza-horizon-5", "Xbox")].map(|(k, p)| (k.to_string(), p.to_string()));
    assert_eq!(keys(&done), all);
    assert_eq!((value(&done["racer"], "f1-23", "playtime")["value"].as_i64(), value(&done["racer"], "forza-horizon-5", "playtime")["value"].as_i64()), (Some(5400), Some(73200)));
    // once more: the same games, the same values, nothing to decide
    let (again, _) = import(&done["racer"], 2);
    assert_eq!(again["racer"], done["racer"]);
    assert!(again["games"].as_array().unwrap().iter().all(|g| g["taken"] == 0 && g["look"] == 0 && g["new"] == false), "{}", again["games"]);
    // hidden games are a reason to say so, and not an empty library
    answers(|path, _| path.contains("GetOwnedGames").then(|| (200, json!({ "response": {} }), "")));
    assert!(r.ask("library", json!({ "service": "steam", "racer": games(json!([])), "run": 3 }))["trouble"]["text"].as_str().unwrap().contains("public"));
}

fn race(names: &[&str]) -> String {
    let drivers: String = names.iter().enumerate().map(|(i, n)| format!("<Driver><Name>{n}</Name><isPlayer>1</isPlayer><Position>{}</Position><Laps>5</Laps><FinishStatus>Finished Normally</FinishStatus></Driver>", i + 1)).collect();
    format!("<rFactorXML><RaceResults><TrackCourse>Monza</TrackCourse><Race><DateTime>1456941184</DateTime>{drivers}</Race></RaceResults></rFactorXML>")
}

#[test]
fn the_person_says_once_who_they_are() {
    let r = ready();
    let place = |name: &str, names: &[&str]| { let f = r.folder.join(name); fs::create_dir_all(&f).unwrap(); fs::write(f.join("race.xml"), race(names)).unwrap(); f };
    let look = |game: &str, place: &Path| r.ask("from-folder", json!({ "game": game, "reader": "rfactor-xml", "place": place }));
    let who = |v: &Value, names: &[&str]| r.ask("from-people", json!({ "scan": v["scan"], "who": names }))["haul"].clone();
    let wins = |haul: &Value| haul["findings"].as_array().unwrap().iter().find(|f| f["stat"] == "wins").map(|f| f["value"].as_i64().unwrap());
    let (a, b, c) = (place("a", &["Zoë", "Max"]), place("b", &["Max", "Zoë", "Ann"]), place("c", &["Ann", "Ben"]));
    let first = look("rfactor-2", &a);
    assert!(first["haul"].is_null() && first["me"].is_null(), "nobody is guessed");
    assert_eq!(wins(&who(&first, &["Zoë"])), Some(1));
    // the same person in another game with the same kind of files
    let second = look("automobilista", &b);
    assert_eq!((second["me"].clone(), wins(&second["haul"])), (json!(["Zoë"]), Some(0)));
    assert_eq!(second["people"].as_array().unwrap().len(), 3, "so that it can be changed");
    // "Not me"
    who(&second, &["Max"]);
    assert_eq!(look("rfactor-2", &a)["me"], json!(["Max"]));
    // not in there: asked again, also when there is only one name, and the other one stays known
    let third = look("rfactor-2", &c);
    assert!(third["haul"].is_null() && third["me"].is_null());
    assert!(look("rfactor-2", &place("d", &["Ben"]))["haul"].is_null());
    let third = look("rfactor-2", &c);
    who(&third, &["Ann"]);
    assert_eq!((look("rfactor-2", &c)["me"].clone(), look("rfactor-2", &a)["me"].clone()), (json!(["Ann"]), json!(["Max"])));
    // other kinds of files know nothing of it, and it can be forgotten
    let now = r.ask("services", json!({}))["drivers"].clone();
    assert_eq!((now[0]["id"].as_str(), now[0]["names"].clone(), now.as_array().unwrap().len()), (Some("rfactor-xml"), json!(["Ann", "Max"]), 1));
    assert!(now[0]["of"].as_str().unwrap().contains("rFactor 2"));
    let r = r.again(None);
    assert_eq!(r.ask("forget-driver", json!({ "id": "rfactor-xml" }))["drivers"], json!([]));
    assert!(r.ask("from-folder", json!({ "game": "rfactor-2", "reader": "rfactor-xml", "place": r.folder.join("a") }))["haul"].is_null());
}

#[test]
fn another_steam_account_is_another_person_on_this_pc_too() {
    let r = ready();
    let f = r.folder.join("userdata/10/config");
    fs::create_dir_all(&f).unwrap();
    fs::write(f.join("localconfig.vdf"), "\"Store\"\n{\n\"friends\"\n{\n\"PersonaName\"\t\"Zoë\"\n}\n\"apps\"\n{\n\"1551360\"\n{\n\"Playtime\"\t\"60\"\n}\n}\n}\n").unwrap();
    connect(&r, "steam", "st-good", "zoe");
    let got = r.ask("from-folder", json!({ "game": "forza-horizon-5", "reader": "steam-local", "place": f }));
    assert_eq!((got["me"].clone(), got["haul"]["findings"][0]["value"].as_i64()), (json!(["Zoë"]), Some(3600)));
    r.ask("from-people", json!({ "scan": got["scan"], "who": ["10"] }));
    let known = || r.ask("services", json!({}))["drivers"].clone();
    connect(&r, "steam", "st-good", "");
    assert_eq!((known()[0]["of"].as_str(), known()[0]["names"].clone()), (Some("Steam on this PC"), json!(["Zoë"])), "the same account again changes nothing");
    connect(&r, "steam", "st-other", "max");
    assert_eq!(known(), json!([]));
}

#[test]
fn a_key_for_claude_without_credit_is_said_in_plain_words() {
    let r = ready();
    let connected = r.ask("ai-connect", json!({ "provider": "claude", "key": "ai-good" }));
    assert_eq!(connected["ai"]["state"], "connected");
    let picture = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/pictures/statistics.png");
    for status in [400, 402] {
        answers(move |path, _| path.ends_with("/messages").then(|| (status, json!({ "type": "error", "error": { "type": "invalid_request_error", "message": "Your credit balance is too low to access the Anthropic API. Please go to Plans & Billing to upgrade or purchase credits. SECRET" } }), "")));
        let e = error(&r.ask("from-picture", json!({ "game": "gran-turismo-7", "path": picture, "send": true })));
        assert!(e.contains("key works") && e.contains("no credit") && !e.contains("SECRET") && !e.contains("Plans & Billing"), "{e}");
        assert_eq!(r.ask("services", json!({}))["ai"]["state"], "trouble");
    }
    // the key still works: a check says so
    assert_eq!(r.ask("service-refresh", json!({ "id": "ai" }))["ai"]["state"], "connected");
    answers(|_, _| Some((400, json!({}), "")));
    assert!(r.ask("service-refresh", json!({ "id": "ai" }))["trouble"]["text"].as_str().unwrap().contains("single workspace"));
    answers(|_, _| Some((401, json!({}), "")));
    let now = r.ask("service-refresh", json!({ "id": "ai" }));
    assert_eq!((now["ai"]["state"].as_str(), now["ai"]["hasKey"].as_bool()), (Some("key-needed"), Some(true)));
    *SPECIAL.lock().unwrap() = None;
    assert_eq!(r.ask("service-refresh", json!({ "id": "ai" }))["ai"]["state"], "connected", "a refused key may work again");
    r.person.asked();
    for id in ["ai", "ai-credit", "https://evil.example"] { r.ask("service-page", json!({ "id": id })); }
    assert_eq!(r.person.asked(), ["https://platform.claude.com/keys/api-keys", "https://platform.claude.com/spending/billing"]);
}

/// Steam's own list of who is signed in on this PC, in the Steam folder that stands beside the stand-in.
fn signed_in(r: &Room, users: &[(&str, &str)]) {
    let f = r.folder.join("Roaming/StatRacers/steam/config");
    fs::create_dir_all(&f).unwrap();
    let users: String = users.iter().map(|(id, name)| format!("\t\"{id}\"\n\t{{\n\t\t\"AccountName\"\t\t\"login-secret\"\n\t\t\"PersonaName\"\t\t\"{name}\"\n\t}}\n")).collect();
    fs::write(f.join("loginusers.vdf"), format!("\"users\"\n{{\n{users}}}\n")).unwrap();
}

#[test]
fn a_strangers_steam_account_is_noticed_and_put_right_with_the_same_key() {
    let (zoe, max) = ("76561197960265738", "76561197960265999");
    let doubt = |v: &Value| service(v, "steam")["doubt"].as_bool().unwrap();
    let r = ready();
    // a bare name leads to whoever has it in the address; a whole address or a number is what the person meant
    assert!(doubt(&connect(&r, "steam", "st-good", "zoe")));
    for exact in ["https://steamcommunity.com/id/zoe/", zoe, "steamcommunity.com/profiles/76561197960265738"] { assert!(!doubt(&connect(&r, "steam", "st-good", exact)), "{exact}"); }
    // a new key says nothing about whose account it is
    assert!(!doubt(&connect(&r, "steam", "st-newer", "")));
    connect(&r, "steam", "st-good", "zoe");
    assert!(doubt(&connect(&r, "steam", "st-newer", "")));
    // the account of this PC is known, by number and by the name others see; nothing else in Steam's list is
    signed_in(&r, &[(max, "Zoë")]);
    let now = r.ask("services", json!({}));
    assert_eq!((service(&now, "steam")["here"].clone(), service(&now, "steam")["number"].as_str(), doubt(&now)), (json!([{ "id": max, "name": "Zoë" }]), Some(zoe), true));
    assert!(!now.to_string().contains("login-secret"));
    // the right one, with the key that is there and for the same driver
    let was = used(&now, "steam");
    heard();
    let now = connect(&r, "steam", "", max);
    assert_eq!((service(&now, "steam")["account"].as_str(), service(&now, "steam")["number"].as_str(), doubt(&now), state(&now, "steam"), used(&now, "steam")), (Some("Max"), Some(max), false, "connected".into(), was));
    assert!(heard().iter().all(|p| p.contains("GetPlayerSummaries")));
    assert_eq!(keys::load("steam").unwrap().text, "st-newer");
    // and from now on its games are the ones that are asked for
    r.ask("library", json!({ "service": "steam", "racer": games(json!([])), "run": 1 }));
    let asked = heard();
    assert!(asked.iter().any(|p| p.contains(max)) && !asked.iter().any(|p| p.contains(zoe)), "{asked:?}");
    // someone signed in here needs no question, whatever was typed
    signed_in(&r, &[(zoe, "Zoë")]);
    assert!(!doubt(&connect(&r, "steam", "", "zoe")));
    // the person's word counts, also without Steam on this PC
    signed_in(&r, &[]);
    assert!(doubt(&r.ask("services", json!({}))));
    heard();
    let now = connect(&r, "steam", "", zoe);
    assert_eq!((doubt(&now), heard().len()), (false, 0));
    // an account Steam does not know changes nothing, and a refused key has to be entered anew
    answers(|path, _| path.contains("GetPlayerSummaries").then(|| (200, json!({ "response": { "players": [] } }), "")));
    assert!(error(&connect(&r, "steam", "", max)).contains("no profile with this number"));
    assert_eq!(service(&r.ask("services", json!({})), "steam")["number"], zoe);
    answers(|_, _| Some((401, json!({}), "")));
    r.ask("service-refresh", json!({ "id": "steam" }));
    assert_eq!(error(&connect(&r, "steam", "", zoe)), "Paste the key first.");
    // nothing of this exists for the others
    assert_eq!(error(&connect(&r, "xbox", "", "zoe")), "Paste the key first.");
    r.ask("service-disconnect", json!({ "id": "steam" }));
    assert_eq!(error(&connect(&r, "steam", "", zoe)), "Paste the key first.");
}
