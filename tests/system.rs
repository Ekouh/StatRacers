//! New versions, the guide, bug reports and the program's own settings, through the same requests the interface makes.
//! GitHub is a stand-in on this PC; no test ever asks the real one.
mod common;
use common::{start, Room};
use serde_json::{json, Value};
use statracers::{online, version};
use std::{fs, io::{Read, Write}, net::TcpListener, path::Path, sync::{Mutex, OnceLock}};

/// What the stand-in answers next: the status line with headers, and the text. And how often it was asked.
static NEXT: Mutex<(String, String, usize)> = Mutex::new((String::new(), String::new(), 0));

/// What lies on GitHub as StatRacers.exe.
static FILE: Mutex<Vec<u8>> = Mutex::new(Vec::new());

fn github(status: &str, text: &Value) {
    static RUNS: OnceLock<()> = OnceLock::new();
    RUNS.get_or_init(|| {
        let server = TcpListener::bind("127.0.0.1:0").unwrap();
        online::stand_in(&format!("http://{}", server.local_addr().unwrap()));
        std::thread::spawn(move || for s in server.incoming() {
            let mut s = s.unwrap();
            let mut ask = [0; 4096];
            let n = s.read(&mut ask).unwrap_or(0);
            if ask[..n].starts_with(b"GET /files/Ekouh/StatRacers/releases/download/v99.1/StatRacers.exe ") {
                let file = FILE.lock().unwrap();
                let _ = s.write_all(format!("HTTP/1.1 200 OK\r\nContent-Length: {}\r\nConnection: close\r\n\r\n", file.len()).as_bytes());
                let _ = s.write_all(&file);
                continue;
            }
            assert!(ask[..n].starts_with(b"GET /github/repos/Ekouh/StatRacers/releases?per_page=30 "));
            let mut next = NEXT.lock().unwrap();
            next.2 += 1;
            let _ = s.write_all(format!("HTTP/1.1 {}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}", next.0, next.1.len(), next.1).as_bytes());
        });
    });
    *NEXT.lock().unwrap() = (status.into(), text.to_string(), 0);
}
fn asked() -> usize { NEXT.lock().unwrap().2 }

fn file(r: &Room) -> std::path::PathBuf { r.folder.join("Roaming/StatRacers/program.json") }
fn kept(r: &Room) -> Value { serde_json::from_str(&fs::read_to_string(file(r)).unwrap()).unwrap() }

#[test]
fn a_newer_version_is_found_at_every_start_and_remembered() {
    let r = start(None);
    github("200 OK", &json!([{ "tag_name": "v99.1", "name": "", "body": "- Better", "published_at": "2027-01-10T12:00:00Z" }]));
    assert_eq!(r.ask("start", json!({}))["program"]["found"], Value::Null);
    let first = r.ask("update-check", json!({ "hand": false }));
    assert_eq!((first["state"].as_str(), first["version"].as_str(), first["notes"].as_str(), first["told"].as_bool()), (Some("available"), Some("99.1.0"), Some("• Better"), Some(false)));
    r.ask("update-told", json!({ "version": "99.1.0" }));
    // a start shortly after another one asks as well: the new version may have come in between
    let second = r.ask("update-check", json!({ "hand": false }));
    assert_eq!((second["state"].as_str(), second["told"].as_bool(), second["quick"].as_bool(), asked()), (Some("available"), Some(true), Some(false), 2));
    assert_eq!((r.ask("update-check", json!({ "hand": true }))["told"].as_bool(), asked()), (Some(true), 3));
    r.ask("release-page", json!({}));
    // while there is a stand-in the pretended desktop still notes the page itself
    assert_eq!(r.person.asked(), ["https://github.com/Ekouh/StatRacers/releases/tag/v99.1"]);
    let r = r.again(None);
    assert_eq!(r.ask("start", json!({}))["program"]["found"]["version"], "99.1.0");
    // a broken answer does not take away what was found; a good one without anything newer does
    github("500 Oh", &json!(null));
    assert_eq!(r.ask("update-check", json!({ "hand": true }))["state"], "failed");
    assert_eq!(kept(&r)["found"]["tag"], "v99.1");
    github("200 OK", &json!([{ "tag_name": "2.0", "name": "v2.0.1" }]));
    assert_eq!((r.ask("update-check", json!({ "hand": true }))["state"].as_str(), kept(&r)["found"].is_null()), (Some("current"), true));
}

#[test]
fn a_limit_says_when_it_ends_and_the_switch_is_obeyed() {
    let r = start(None);
    let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_secs();
    for (headers, wait) in [(format!("X-RateLimit-Remaining: 0\r\nX-RateLimit-Reset: {}", now + 600), 600), ("Retry-After: 60".into(), 60)] {
        github(&format!("403 No\r\n{headers}"), &json!({}));
        let until = r.ask("update-check", json!({ "hand": true }))["until"].as_u64().unwrap();
        assert!((now + wait - 2..=now + wait + 10).contains(&until), "{until} {now}");
    }
    github("200 OK", &json!([]));
    r.ask("updates-switch", json!({ "on": false }));
    assert_eq!((r.ask("update-check", json!({ "hand": false }))["state"].as_str(), asked()), (Some("skipped"), 0));
    assert_eq!(r.ask("start", json!({}))["program"]["updates"], false);
}

#[test]
fn the_guide_comes_once_for_each_version() {
    let guide = |r: &Room| r.ask("start", json!({}))["program"]["guide"].as_str().unwrap().to_string();
    let r = start(None);
    assert_eq!((guide(&r), guide(&r)), ("welcome".into(), "welcome".into()), "until it was seen");
    r.ask("guide-seen", json!({}));
    assert_eq!((guide(&r), kept(&r)["tutorial"].as_str()), (String::new(), Some(version::TEXT)));
    // an update; an entry of a version that does not exist yet stays
    fs::write(file(&r), json!({ "since": "2.0.1", "tutorial": "2.0.1", "future": { "a": 1 } }).to_string()).unwrap();
    assert_eq!(guide(&r), "news");
    r.ask("guide-seen", json!({}));
    assert_eq!(kept(&r)["future"], json!({ "a": 1 }));
    // someone who comes from a version that had no such file, and one whose file is damaged
    for left in ["", "{ damaged"] {
        fs::write(file(&r), left).unwrap();
        fs::write(r.folder.join("Roaming/StatRacers/window.txt"), "X=1").unwrap();
        assert_eq!(guide(&r), "news");
    }
}

#[test]
fn reports_and_links_only_open_pages_of_the_project() {
    let r = start(None);
    assert_eq!(r.ask("report-page", json!({ "title": "A \"b\" & c", "body": "x\ny" }))["opened"], true);
    assert_eq!(r.ask("report-page", json!({ "title": "a", "body": "x".repeat(3000) }))["opened"], false);
    for id in ["source", "support", "https://evil.example", ""] { r.ask("program-page", json!({ "id": id })); }
    assert_eq!(r.person.asked(), ["https://github.com/Ekouh/StatRacers/issues/new?title=A+%22b%22+%26+c&body=x%0Ay", "https://github.com/Ekouh/StatRacers", "https://ko-fi.com/ekouh"]);
    let facts = r.ask("report-facts", json!({}));
    assert!(facts["windows"].as_str().unwrap().starts_with("Windows 1") && !facts["webview"].as_str().unwrap().is_empty(), "{facts}");
}

/// The version stands in Cargo.toml. These places tell people about it in words, and are easily forgotten.
#[test]
fn everything_written_for_people_knows_this_version() {
    let read = |f: &str| fs::read_to_string(Path::new(env!("CARGO_MANIFEST_DIR")).join(f)).unwrap();
    assert!(read("ui/js/ui/guide.js").contains(&format!("const NEWS = {{ version: \"{}\"", version::TEXT)), "say what is new in ui/js/ui/guide.js");
    assert!(read("CHANGELOG.md").contains(&format!("\n## {}", version::TEXT)), "CHANGELOG.md");
    assert!(read("README.md").contains(&format!("**v{}**", version::TEXT)), "README.md");
}

/// Something that says it is StatRacers in this version, and that Windows cannot start.
fn pretended(v: &str) -> Vec<u8> {
    let wide = |s: &str| s.encode_utf16().flat_map(u16::to_le_bytes).collect::<Vec<u8>>();
    [&b"MZ StatRacers"[..], &wide("FileVersion\0"), &[0, 0], &wide(v), &[0, 0]].concat()
}

fn until(r: &Room, stage: &str) -> Value {
    for _ in 0..400 {
        let now = r.ask("update-state", json!({}));
        if now["stage"] == stage { return now; }
        assert!(!["failed", "installed"].contains(&now["stage"].as_str().unwrap()), "{now}");
        std::thread::sleep(std::time::Duration::from_millis(25));
    }
    panic!("never {stage}: {}", r.ask("update-state", json!({})));
}

#[test]
fn an_update_is_put_in_place_and_back_when_it_does_not_start() {
    let r = start(None);
    let home = r.folder.join("program");
    fs::create_dir_all(&home).unwrap();
    let (program, old) = (home.join("StatRacers.exe"), pretended(version::TEXT));
    let there = || { let mut v: Vec<_> = fs::read_dir(&home).unwrap().map(|e| e.unwrap().file_name().into_string().unwrap()).collect(); v.sort(); v };
    fs::write(&program, &old).unwrap();
    let offer = |file: &[u8], sum: &[u8]| {
        *FILE.lock().unwrap() = file.to_vec();
        github("200 OK", &json!([{ "tag_name": "v99.1", "assets": [{ "name": "StatRacers.exe", "state": "uploaded", "size": file.len(), "digest": format!("sha256:{}", statracers::update::sha256(sum)) }] }]));
    };
    let new = pretended("99.1.0");
    // a damaged file and one of another version leave everything as it was
    for (file, sum, why) in [(&new, &old, "damaged"), (&pretended("99.0.9"), &pretended("99.0.9"), "version 99.0.9")] {
        offer(file, sum);
        assert_eq!(r.ask("update-check", json!({ "hand": false }))["quick"], true);
        r.ask("update-start", json!({}));
        let said = until(&r, "failed")["text"].as_str().unwrap().to_string();
        assert!(said.contains(why) && said.contains("Nothing was changed"), "{said}");
        assert_eq!((there(), fs::read(&program).unwrap() == old), (vec!["StatRacers.exe".to_string()], true));
        assert!(r.ask_bad("update-restart").contains("no update"));
    }
    offer(&new, &new);
    // without a look before it, it asks GitHub itself
    let r = r.again(None);
    r.ask("update-start", json!({}));
    // a second click changes nothing
    r.ask("update-start", json!({}));
    let done = until(&r, "installed");
    assert_eq!((done["version"].as_str(), done["total"].as_u64(), asked()), (Some("99.1.0"), Some(new.len() as u64), 1));
    assert_eq!((there(), fs::read(&program).unwrap() == new, fs::read(home.join("StatRacers.old.exe")).unwrap() == old), (vec!["StatRacers.exe".to_string(), "StatRacers.old.exe".into()], true, true));
    assert_eq!(kept(&r)["updating"], json!({ "from": version::TEXT, "to": "99.1.0" }));
    // another window of the old version sees that there is nothing left to load
    let r = r.again(None);
    r.ask("update-start", json!({}));
    until(&r, "installed");
    let said = r.ask_bad("update-restart");
    assert!(said.contains("did not start") && said.contains("back in its place"), "{said}");
    assert_eq!((there(), fs::read(&program).unwrap() == old, kept(&r)["updating"].is_null()), (vec!["StatRacers.exe".to_string()], true, true));
}

#[test]
fn whoever_comes_from_an_update_is_told_once() {
    let r = start(None);
    r.ask("updates-switch", json!({ "on": true }));
    let note = |from: &str, to: &str| { let mut k = kept(&r); k["updating"] = json!({ "from": from, "to": to }); fs::write(file(&r), k.to_string()).unwrap(); };
    let home = r.folder.join("program");
    fs::create_dir_all(&home).unwrap();
    for f in ["StatRacers.exe", "StatRacers.new.exe", "StatRacers.old.exe"] { fs::write(home.join(f), "x").unwrap(); }
    note("2.3.9", version::TEXT);
    assert_eq!(r.ask("start", json!({}))["program"]["updated"], "2.3.9");
    r.ask("window", json!({ "action": "show" }));
    assert!(kept(&r)["updating"].is_null() && !home.join("StatRacers.new.exe").exists() && home.join("StatRacers.old.exe").exists());
    assert!(r.ask("start", json!({}))["program"]["updated"].is_null());
    // one that waits for another version is none of our business
    note("2.3.9", "99.1.0");
    r.ask("window", json!({ "action": "show" }));
    assert_eq!((kept(&r)["updating"]["to"].as_str(), r.ask("start", json!({}))["program"]["updated"].is_null()), (Some("99.1.0"), true));
}
