//! New versions, the guide, bug reports and the program's own settings, through the same requests the interface makes.
//! GitHub is a stand-in on this PC; no test ever asks the real one.
mod common;
use common::{start, Room};
use serde_json::{json, Value};
use statracers::{online, version};
use std::{fs, io::{Read, Write}, net::TcpListener, path::Path, sync::{Mutex, OnceLock}};

/// What the stand-in answers next: the status line with headers, and the text. And how often it was asked.
static NEXT: Mutex<(String, String, usize)> = Mutex::new((String::new(), String::new(), 0));

fn github(status: &str, text: &Value) {
    static RUNS: OnceLock<()> = OnceLock::new();
    RUNS.get_or_init(|| {
        let server = TcpListener::bind("127.0.0.1:0").unwrap();
        online::stand_in(&format!("http://{}", server.local_addr().unwrap()));
        std::thread::spawn(move || for s in server.incoming() {
            let mut s = s.unwrap();
            let mut ask = [0; 4096];
            let n = s.read(&mut ask).unwrap_or(0);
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
fn a_newer_version_is_found_once_a_day_and_remembered() {
    let r = start(None);
    github("200 OK", &json!([{ "tag_name": "v99.1", "name": "", "body": "- Better", "published_at": "2027-01-10T12:00:00Z" }]));
    assert_eq!(r.ask("start", json!({}))["program"]["found"], Value::Null);
    let first = r.ask("update-check", json!({ "hand": false }));
    assert_eq!((first["state"].as_str(), first["version"].as_str(), first["notes"].as_str(), first["told"].as_bool()), (Some("available"), Some("99.1.0"), Some("• Better"), Some(false)));
    r.ask("update-told", json!({ "version": "99.1.0" }));
    assert_eq!((r.ask("update-check", json!({ "hand": false }))["state"].as_str(), asked()), (Some("skipped"), 1));
    // by hand it always asks
    assert_eq!((r.ask("update-check", json!({ "hand": true }))["told"].as_bool(), asked()), (Some(true), 2));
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
    fs::write(file(&r), kept(&r).to_string().replace("checked", "earlier")).unwrap();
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
