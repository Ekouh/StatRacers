//! Whole workflows through the program's own requests, with someone else answering the file windows.
use serde_json::{json, Value};
use statracers::api::{Api, Desktop, Target, WindowAction};
use std::{collections::VecDeque, fs, path::{Path, PathBuf}, sync::{Arc, Mutex, MutexGuard, OnceLock}};

/// Answers for file windows, in order, and what was asked.
#[derive(Default)]
struct Person { files: VecDeque<Option<PathBuf>>, yes: bool, asked: Vec<String> }

#[derive(Clone, Default)]
struct Pretend(Arc<Mutex<Person>>, /** Locked while the person is still thinking. */ Arc<Mutex<()>>);

impl Pretend {
    fn choose(&self, what: String) -> Option<PathBuf> { self.0.lock().unwrap().asked.push(what); drop(self.1.lock()); let mut p = self.0.lock().unwrap(); p.files.pop_front().expect("a file window opened that nobody expected") }
    fn will(&self, file: Option<PathBuf>) { self.0.lock().unwrap().files.push_back(file); }
    fn asked(&self) -> Vec<String> { std::mem::take(&mut self.0.lock().unwrap().asked) }
}

impl Desktop for Pretend {
    fn choose_profile(&self, near: Option<&Path>) -> Option<PathBuf> { self.choose(format!("open near {}", near.map_or(String::new(), |p| p.display().to_string()))) }
    fn choose_picture(&self) -> Option<PathBuf> { self.choose("picture".into()) }
    fn choose_target(&self, kind: Target, suggest: &Path) -> Option<PathBuf> { self.choose(format!("{kind:?} {}", suggest.file_name().unwrap().to_string_lossy())) }
    fn confirm(&self, question: &str) -> bool { let mut p = self.0.lock().unwrap(); p.asked.push(question.into()); p.yes }
    fn window(&self, _: WindowAction) {}
    fn reveal(&self, _: &Path) {}
}

struct Room { api: Api<Pretend>, person: Pretend, folder: PathBuf, _one_at_a_time: MutexGuard<'static, ()> }

/// A freshly started program with an empty settings folder. The settings folder belongs to the whole process, so tests take turns.
fn start(file: Option<&Path>) -> Room {
    static TURN: OnceLock<Mutex<()>> = OnceLock::new();
    let turn = TURN.get_or_init(Mutex::default).lock().unwrap_or_else(|e| e.into_inner());
    let folder = std::env::temp_dir().join(format!("statracers-workflows-{}", std::process::id()));
    if file.is_none() { let _ = fs::remove_dir_all(&folder); }
    fs::create_dir_all(&folder).unwrap();
    std::env::set_var("APPDATA", folder.join("Roaming"));
    let person = Pretend::default();
    Room { api: Api::new(person.clone(), file), person, folder, _one_at_a_time: turn }
}

impl Drop for Room {
    fn drop(&mut self) { let _ = fs::remove_dir_all(&self.folder); }
}

impl Room {
    fn ask(&self, call: &str, body: Value) -> Value {
        let r = self.api.handle(call, body.to_string().as_bytes());
        let v: Value = serde_json::from_slice(&r.body).unwrap();
        assert_eq!(r.status == 200, v.get("error").is_none(), "{v}");
        v
    }
    /// Sends the card with some values changed, as the interface does after every edit.
    fn edit(&self, card: &Value, changes: Value) -> Value {
        let mut card = card.clone();
        for (k, v) in changes.as_object().unwrap() { card["profile"][k] = v.clone(); }
        card["dirty"] = self.ask("sync", json!({ "profile": card["profile"], "view": card["view"] }))["dirty"].clone();
        card
    }
    fn save(&self, card: &Value, ask: bool) -> Value { self.ask("save", json!({ "profile": card["profile"], "view": card["view"], "ask": ask })) }
    /// The same program, closed and started again.
    fn again(mut self, file: Option<&Path>) -> Room {
        self.api.finish();
        self.person = Pretend::default();
        self.api = Api::new(self.person.clone(), file);
        self
    }
}

#[test]
fn saving_opening_and_starting_with_a_file() {
    let r = start(None);
    let card = r.edit(&r.ask("start", json!({})), json!({ "name": "Zoë/Max", "morale": 91 }));
    assert_eq!(card["dirty"], true);
    r.person.will(None);
    assert_eq!(r.save(&card, false)["cancelled"], true);
    let file = r.folder.join("名前 1.txt");
    r.person.will(Some(file.clone()));
    let saved = r.save(&card, false);
    assert_eq!((saved["dirty"].as_bool(), saved["file"].as_str()), (Some(false), file.to_str()));
    assert_eq!(r.person.asked(), ["Profile Zoë Max.txt", "Profile Zoë Max.txt"]);
    // the second time nobody is asked
    r.save(&r.edit(&saved, json!({ "team": "Blue" })), false);
    assert!(r.person.asked().is_empty());
    let new = r.ask("new", json!({}));
    assert_eq!((new["profile"]["name"].as_str(), new["file"].is_null(), new["dirty"].as_bool()), (Some(""), true, Some(false)));
    r.person.will(Some(file.clone()));
    assert_eq!(r.ask("open", r.ask("pick-profile", json!({})))["profile"]["team"], "Blue");
    // a file from a double click is only named at the start, so that a slow one cannot keep the window away
    let r = r.again(Some(&file));
    let first = r.ask("start", json!({}));
    assert_eq!((first["profile"]["name"].as_str(), first["waiting"].as_str()), (Some(""), file.to_str()));
    assert_eq!(r.ask("open", json!({ "path": first["waiting"] }))["profile"]["morale"], 91);
    // after F5 the open card comes back, not the file
    let second = r.ask("start", json!({}));
    assert_eq!((second["profile"]["morale"].as_i64(), second["waiting"].is_null()), (Some(91), true));
}

#[test]
fn files_that_cannot_be_used_leave_the_card_alone() {
    let r = start(None);
    let card = r.edit(&r.ask("start", json!({})), json!({ "name": "Kept" }));
    let list = r.folder.join("shopping.txt");
    fs::write(&list, "milk\neggs=6\n").unwrap();
    for f in [list, r.folder.join("missing.txt"), r.folder.clone()] {
        assert!(r.ask("open", json!({ "path": f }))["error"].as_str().unwrap().contains("could not be opened"));
    }
    assert_eq!(r.edit(&card, json!({}))["dirty"], true);
}

#[test]
fn a_failed_save_keeps_the_card_unsaved() {
    let r = start(None);
    let card = r.edit(&r.ask("start", json!({})), json!({ "name": "A" }));
    r.person.will(Some(r.folder.join("missing folder").join("a.txt")));
    assert!(r.save(&card, false)["error"].as_str().unwrap().starts_with("The profile was not saved"));
    assert_eq!(r.edit(&card, json!({}))["dirty"], true);
}

#[test]
fn only_one_file_window_opens_at_a_time() {
    let r = start(None);
    let card = r.ask("start", json!({}));
    r.person.will(Some(r.folder.join("me.png")));
    std::thread::scope(|s| {
        let thinking = r.person.1.lock().unwrap();
        let first = s.spawn(|| r.ask("pick-picture", json!({})));
        while r.person.0.lock().unwrap().asked.is_empty() { std::thread::yield_now(); }
        // a second one is as if the person had closed it again; everything without a file window still works
        assert_eq!(r.ask("pick-profile", json!({}))["cancelled"], true);
        assert_eq!(r.edit(&card, json!({ "name": "A" }))["dirty"], true);
        drop(thinking);
        assert!(first.join().unwrap()["path"].as_str().unwrap().ends_with("me.png"));
    });
}

#[test]
fn the_look_belongs_to_the_person() {
    let r = start(None);
    let first = r.ask("start", json!({}));
    assert_eq!((first["profile"]["primary"].as_str(), first["view"]["trading"].as_bool()), (Some("#FF7B00"), Some(false)));
    // changing only the look of a card that was never saved loses nothing, so nobody has to be asked
    assert_eq!(r.edit(&first, json!({ "primary": "#00AAFF", "background": "Dots" }))["dirty"], false);
    let other = r.folder.join("other.txt");
    fs::write(&other, "Driver Name=B\nPrimary Colour=#111111\nGlow=20\n").unwrap();
    let opened = r.ask("open", json!({ "path": other }));
    r.edit(&opened, json!({ "glow": 90 }));
    let r = r.again(None);
    let card = r.ask("start", json!({}));
    let look = |k: &str| card["profile"][k].clone();
    assert_eq!((look("primary"), look("background"), look("glow"), look("name")), (json!("#00AAFF"), json!("Dots"), json!(90), json!("")));
}

#[test]
fn exporting_one_and_two_pictures() {
    let r = start(None);
    let png = b"\x89PNG\r\n\x1a\n\0\0\0\rIHDR\0\0\0\x01\0\0\0\x01\x08\x06\0\0\0\x1f\x15\xc4\x89\0\0\0\0IEND\xaeB`\x82".as_slice();
    r.person.will(None);
    assert_eq!(r.ask("export", json!({ "name": "A - Info Card", "sides": 1 }))["cancelled"], true);
    r.person.will(Some(r.folder.join("card")));
    assert_eq!(r.ask("export", json!({ "name": "A - Info Card", "sides": 1 }))["files"][0].as_str(), r.folder.join("card.png").to_str());
    assert_eq!(r.api.handle("export/0", png).status, 200);
    let written = fs::read(r.folder.join("card.png")).unwrap();
    assert!(written.starts_with(b"\x89PNG") && written[37..41] == *b"pHYs", "{written:?}");
    assert_eq!(r.api.handle("export/1", png).status, 404);
    assert_eq!(r.api.handle("export/0", b"no picture").status, 422);
    // two sides: Windows asked about "card.png", so the program asks about the two real names
    fs::write(r.folder.join("card-back.png"), "old").unwrap();
    r.person.will(Some(r.folder.join("card.png")));
    r.person.asked();
    assert_eq!(r.ask("export", json!({ "name": "A", "sides": 2 }))["cancelled"], true);
    assert_eq!(r.person.asked()[1], "card-back.png is already in this folder. Replace?");
    r.person.0.lock().unwrap().yes = true;
    r.person.will(Some(r.folder.join("card.png")));
    assert_eq!(r.ask("export", json!({ "name": "A", "sides": 2 }))["files"].as_array().unwrap().len(), 2);
    assert_eq!(r.api.handle("export/1", png).status, 200);
    assert_ne!(fs::read(r.folder.join("card-back.png")).unwrap(), b"old");
}

#[test]
fn a_profile_cannot_make_the_program_visit_an_unknown_computer() {
    let r = start(None);
    let shared = r.folder.join("from a friend.txt");
    for picture in [r"\\statracers-test.invalid\share\me.png", r"\\.\UNC\statracers-test.invalid\share\me.png", r"\??\UNC\statracers-test.invalid\share\me.png"] {
        let _ = fs::remove_file(r.folder.join("me.png"));
        fs::write(&shared, format!("Driver Name=A\nPortrait={picture}\n")).unwrap();
        // first the question, and nothing is opened before it is answered
        assert_eq!(r.ask("open", json!({ "path": shared }))["unknown"], json!(["statracers-test.invalid"]));
        assert_ne!(r.ask("start", json!({}))["profile"]["name"], "A");
        let opened = r.ask("open", json!({ "path": shared, "visit": [] }));
        assert!(opened["notes"][0].as_str().unwrap().contains("another computer"));
        // the line itself is not lost
        assert_eq!(opened["profile"]["portrait"], picture);
        assert_eq!(r.ask("picture", json!({ "path": picture }))["error"], "it is on another computer");
        // a copy beside the profile is found
        fs::write(r.folder.join("me.png"), "x").unwrap();
        assert_eq!(r.ask("open", json!({ "path": shared, "visit": [] }))["profile"]["portrait"].as_str(), r.folder.join("me.png").to_str());
        r.ask("new", json!({}));
    }
    // a yes for one computer is no yes for another
    fs::write(&shared, "Portrait=\\\\one.invalid\\a\\1.png\nTeam Logo=\\\\two.invalid\\a\\2.png\n").unwrap();
    assert_eq!(r.ask("open", json!({ "path": shared }))["unknown"], json!(["one.invalid", "two.invalid"]));
    r.ask("open", json!({ "path": shared, "visit": ["one.invalid"] }));
    assert_eq!(r.ask("open", json!({ "path": shared }))["unknown"], json!(["two.invalid"]));
    assert_eq!(r.ask("stop-opening", json!({}))["stopped"], false);
}

#[test]
fn changes_made_by_another_program_are_not_overwritten_silently() {
    let r = start(None);
    let file = r.folder.join("shared.txt");
    fs::write(&file, "Driver Name=A\n").unwrap();
    let card = r.edit(&r.ask("open", json!({ "path": file })), json!({ "team": "Mine" }));
    fs::write(&file, "Driver Name=B\n").unwrap();
    assert_eq!(r.save(&card, false)["changed"].as_str(), file.to_str());
    assert_eq!(fs::read_to_string(&file).unwrap(), "Driver Name=B\n");
    let sure = json!({ "profile": card["profile"], "view": card["view"], "replace": true });
    assert_eq!(r.ask("save", sure)["dirty"], false);
    // its own saving is no surprise, and a file that was deleted is simply written again
    assert_eq!(r.save(&r.edit(&card, json!({ "team": "Two" })), false)["dirty"], false);
    fs::remove_file(&file).unwrap();
    assert_eq!(r.save(&r.edit(&card, json!({ "team": "Three" })), false)["dirty"], false);
}

#[test]
fn the_card_can_be_saved_without_the_interface() {
    let r = start(None);
    let card = r.ask("start", json!({}));
    assert!(!r.api.unsaved());
    r.edit(&card, json!({ "name": "Rescued" }));
    assert!(r.api.unsaved());
    r.person.will(None);
    assert_eq!(r.api.rescue(), Ok(false));
    let file = r.folder.join("rescued.txt");
    r.person.will(Some(file.clone()));
    assert_eq!(r.api.rescue(), Ok(true));
    assert!(fs::read_to_string(file).unwrap().contains("Driver Name=Rescued"));
    assert_eq!(r.ask("start", json!({}))["again"], true);
}

#[test]
fn pictures_that_cannot_be_read_say_why() {
    let r = start(None);
    let bad = r.folder.join("notes.docx");
    fs::write(&bad, "x").unwrap();
    assert!(r.ask("picture", json!({ "path": bad }))["error"].as_str().unwrap().contains("PNG, JPG"));
    assert!(r.ask("picture", json!({ "path": r.folder.join("gone.png") }))["error"].as_str().unwrap().contains("not there any more"));
    assert_eq!(r.api.handle("nonsense", b"{}").status, 404);
}
