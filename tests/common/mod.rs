//! What the workflow tests share: someone who answers the file windows, and a freshly started program.
#![allow(dead_code)]
use serde_json::{json, Value};
use statracers::{api::{Api, Desktop, Pick, Target, WindowAction}, online::keys};
use std::{collections::VecDeque, fs, path::{Path, PathBuf}, sync::{Arc, Mutex, MutexGuard, OnceLock}};

/// Answers for file windows, in order, and what was asked.
#[derive(Default)]
pub struct Person { pub files: VecDeque<Option<PathBuf>>, pub yes: bool, pub asked: Vec<String> }

#[derive(Clone, Default)]
pub struct Pretend(pub Arc<Mutex<Person>>, /** Locked while the person is still thinking. */ pub Arc<Mutex<()>>);

impl Pretend {
    fn choose(&self, what: String) -> Option<PathBuf> { self.0.lock().unwrap().asked.push(what); drop(self.1.lock()); let mut p = self.0.lock().unwrap(); p.files.pop_front().expect("a file window opened that nobody expected") }
    pub fn will(&self, file: Option<PathBuf>) { self.0.lock().unwrap().files.push_back(file); }
    pub fn asked(&self) -> Vec<String> { std::mem::take(&mut self.0.lock().unwrap().asked) }
}

impl Desktop for Pretend {
    fn choose_profile(&self, near: Option<&Path>) -> Option<PathBuf> { self.choose(format!("open near {}", near.map_or(String::new(), |p| p.display().to_string()))) }
    fn choose_picture(&self) -> Option<PathBuf> { self.choose("picture".into()) }
    fn choose_files(&self, what: Pick) -> Vec<PathBuf> { self.choose(format!("{what:?}")).into_iter().collect() }
    fn choose_folder(&self) -> Option<PathBuf> { self.choose("folder".into()) }
    fn choose_target(&self, kind: Target, suggest: &Path) -> Option<PathBuf> { self.choose(format!("{kind:?} {}", suggest.file_name().unwrap().to_string_lossy())) }
    fn confirm(&self, question: &str) -> bool { let mut p = self.0.lock().unwrap(); p.asked.push(question.into()); p.yes }
    fn window(&self, _: WindowAction) {}
    fn reveal(&self, _: &Path) {}
    fn browse(&self, page: &str) { self.0.lock().unwrap().asked.push(page.into()); }
    /// Never the program that runs the tests: an update would put itself in its place.
    fn program(&self) -> Option<PathBuf> { Some(PathBuf::from(std::env::var_os("APPDATA")?).with_file_name("program").join("StatRacers.exe")) }
}

pub struct Room { pub api: Api<Pretend>, pub person: Pretend, pub folder: PathBuf, _one_at_a_time: MutexGuard<'static, ()> }

/// A freshly started program with an empty settings folder. The settings folder belongs to the whole process, so tests take turns.
pub fn start(file: Option<&Path>) -> Room {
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
    fn drop(&mut self) {
        for s in ["garage61", "steam", "xbox", "ai"] { keys::forget(s); }
        let _ = fs::remove_dir_all(&self.folder);
    }
}

impl Room {
    pub fn ask(&self, call: &str, body: Value) -> Value {
        let r = self.api.handle(call, body.to_string().as_bytes());
        let v: Value = serde_json::from_slice(&r.body).unwrap();
        assert_eq!(r.status == 200, v.get("error").is_none(), "{v}");
        v
    }
    /// For a request that has to be refused: what is said about it.
    pub fn ask_bad(&self, call: &str) -> String { let r = self.api.handle(call, b"{}"); assert_ne!(r.status, 200); serde_json::from_slice::<Value>(&r.body).unwrap()["error"].as_str().unwrap().into() }
    /// Sends the card with some values changed, as the interface does after every edit.
    pub fn edit(&self, card: &Value, changes: Value) -> Value {
        let mut card = card.clone();
        for (k, v) in changes.as_object().unwrap() { card["profile"][k] = v.clone(); }
        card["dirty"] = self.ask("sync", json!({ "profile": card["profile"], "view": card["view"], "racer": card["racer"] }))["dirty"].clone();
        card
    }
    pub fn save(&self, card: &Value, ask: bool) -> Value { self.ask("save", json!({ "profile": card["profile"], "view": card["view"], "racer": card["racer"], "ask": ask })) }
    /// The same program, closed and started again.
    pub fn again(mut self, file: Option<&Path>) -> Room {
        self.api.finish();
        self.person = Pretend::default();
        self.api = Api::new(self.person.clone(), file);
        self
    }
}
