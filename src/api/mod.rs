//! The conversation between the interface and the program: small JSON requests, answered here.
//! File windows and the program window sit behind `Desktop`, so every workflow can be tested without a screen.
mod accounts;
mod drivers;
mod export;
mod games;
mod owners;
mod services;
mod system;

use crate::{model::{catalog::Catalog, games::{registry, CLASSES, DISCIPLINES, PLATFORMS}, guides::guides, look::View, profile::Profile, racer::{Racer, LIMITS}}, online::{github::Release, Connections}, session::{companion, Session}, storage, update::{self, Update}};
pub use owners::UNSAVED;
use serde::Deserialize;
use serde_json::{json, Value};
use std::{cell::RefCell, collections::HashSet, path::{Path, PathBuf}};
use std::{sync::{atomic::{AtomicBool, AtomicU64, Ordering}, Arc, Mutex, MutexGuard, TryLockError}, time::Duration};

/// What only the real program can do: ask for files and manage the window.
pub trait Desktop: Send + Sync {
    fn choose_profile(&self, near: Option<&Path>) -> Option<PathBuf>;
    fn choose_picture(&self) -> Option<PathBuf>;
    /// Several files at once. Nothing: the person changed their mind.
    fn choose_files(&self, what: Pick) -> Vec<PathBuf>;
    fn choose_folder(&self) -> Option<PathBuf>;
    /// Asks where to save; `suggest` is a file name, with its folder when that is known.
    fn choose_target(&self, kind: Target, suggest: &Path) -> Option<PathBuf>;
    fn confirm(&self, question: &str) -> bool;
    fn window(&self, what: WindowAction);
    fn reveal(&self, file: &Path);
    /// Opens a page in the person's own browser. Only used for the few addresses written down in this program; what is added to
    /// one, such as the text of a bug report, is encoded and can only be a part of that address.
    fn browse(&self, page: &str);
    /// Where the running StatRacers lies. An update puts the new one there.
    fn program(&self) -> Option<PathBuf>;
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Pick { Pictures, Data }

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Target { Profile, Picture, Print }

#[derive(Clone, Copy, Debug, PartialEq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum WindowAction {
    /// The first picture is ready: bring the window up.
    Show,
    /// The interface has taken over the question whether to close.
    Asking,
    Close,
}

pub struct Reply { pub status: u16, pub mime: &'static str, pub body: Vec<u8> }

impl Reply {
    fn json(v: &Value) -> Self { Self { status: 200, mime: "application/json", body: v.to_string().into_bytes() } }
    fn error(status: u16, text: &str) -> Self { Self { status, ..Self::json(&json!({ "error": text })) } }
}

pub struct Api<D> {
    /// Held only for moments, never while a disk or a person is being waited for.
    session: Mutex<Session>,
    desktop: D,
    /// Taken while a file window is open, so that two quick key presses never open two.
    asking: Mutex<()>,
    /// Other computers that pictures may come from.
    known: Mutex<HashSet<String>>,
    /// Whether the interface has been here before: it starts again after a crash.
    started: AtomicBool,
    /// The file the program was started with, until the interface asks for it.
    waiting: Mutex<Option<PathBuf>>,
    /// The number of the profile that is being read, until it is on the card or the person gives up on it.
    reading: Mutex<Option<u64>>,
    planned: Mutex<Option<export::Planned>>,
    /// What was found in a game's files, until it is known who the person is.
    looked: Mutex<Option<games::Looked>>,
    links: Mutex<Connections>,
    /// See `online::fetch`: for one run through all games.
    shelf: Mutex<Option<accounts::Shelf>>,
    /// The newer version that GitHub named since the start.
    release: Mutex<Option<Release>>,
    update: Arc<Update>,
}

#[derive(Deserialize)]
struct OnScreen { profile: Profile, view: View, /** Only sent when it changed. */ racer: Option<Racer> }

#[derive(Deserialize)]
struct Save { profile: Profile, view: View, racer: Option<Racer>, #[serde(default)] ask: bool, #[serde(default)] replace: bool }

/// `visit` names the unknown computers the person has allowed pictures to be loaded from; it is missing until they were asked.
#[derive(Deserialize)]
struct Open { path: PathBuf, visit: Option<Vec<String>> }

#[derive(Default, Deserialize)]
struct At { path: Option<PathBuf>, /** Only for looking at a screenshot: more kinds of pictures can be read than put on a card. */ #[serde(default)] preview: bool }

#[derive(Deserialize)]
struct Window { action: WindowAction }

/// Largest picture file that is read. Anything bigger is a mistake, and would only make the program hang.
const PICTURE_LIMIT: u64 = 150 << 20;
pub const PICTURE_TYPES: [&str; 4] = ["png", "jpg", "jpeg", "webp"];

impl<D: Desktop> Api<D> {
    /// `file` is a profile dragged onto the program.
    pub fn new(desktop: D, file: Option<&Path>) -> Self {
        Self { session: Mutex::new(Session::start()), desktop, asking: Mutex::default(), known: Mutex::default(), started: AtomicBool::new(false), waiting: Mutex::new(file.map(Path::to_path_buf)), reading: Mutex::default(), planned: Mutex::default(), looked: Mutex::default(), links: Mutex::new(Connections::load()), shelf: Mutex::default(), release: Mutex::default(), update: Arc::default() }
    }

    /// A file the person chose: pictures from the computer it is on are welcome.
    pub fn trust(&self, chosen: &Path) { if let Some(c) = storage::other_computer(chosen) { self.known().insert(c); } }

    fn known(&self) -> MutexGuard<'_, HashSet<String>> { self.known.lock().unwrap_or_else(|e| e.into_inner()) }

    fn is_known(&self, file: &Path) -> bool { storage::other_computer(file).is_none_or(|c| self.known().contains(&c)) }

    fn reading(&self) -> MutexGuard<'_, Option<u64>> { self.reading.lock().unwrap_or_else(|e| e.into_inner()) }

    /// Shows a file window, unless one is open already. Windows needs a moment to put one away, so a request that comes
    /// right after closing it waits for that moment instead of being ignored.
    fn choose<T>(&self, window: impl FnOnce(&D) -> Option<T>) -> Option<T> {
        for _ in 0..30 {
            let _only = match self.asking.try_lock() { Ok(g) => g, Err(TryLockError::Poisoned(e)) => e.into_inner(), Err(TryLockError::WouldBlock) => { std::thread::sleep(Duration::from_millis(25)); continue } };
            return window(&self.desktop);
        }
        None
    }

    fn planned(&self) -> MutexGuard<'_, Option<export::Planned>> { self.planned.lock().unwrap_or_else(|e| e.into_inner()) }
    fn scan(&self) -> MutexGuard<'_, Option<games::Looked>> { self.looked.lock().unwrap_or_else(|e| e.into_inner()) }
    fn session(&self) -> MutexGuard<'_, Session> { self.session.lock().unwrap_or_else(|e| e.into_inner()) }

    /// Writes down anything that is still waiting. Called when the program ends.
    pub fn finish(&self) { self.session().keep_look(); self.update.settle(); }

    /// Answers one request. `path` starts after `/api/`.
    pub fn handle(&self, path: &str, body: &[u8]) -> Reply {
        if let Some(n) = path.strip_prefix("export/") { return self.write_export(n, body); }
        let res = match path {
            "start" => self.start(),
            "sync" => read(body).map(|s: OnScreen| { let mut now = self.session(); now.sync(s.profile, s.view, s.racer); json!({ "dirty": now.dirty() }) }),
            "new" => { let mut now = self.session(); now.new_card(); shown(&now, vec![]) }
            "pick-profile" => { let near = self.session().file.clone(); Ok(self.choose(|d| d.choose_profile(near.as_deref())).map_or_else(cancelled, |p| json!({ "path": p }))) }
            "open" => read(body).and_then(|o: Open| self.open(o)),
            // says whether there was still something to stop; if not, the profile is on the card already
            "stop-opening" => Ok(json!({ "stopped": self.reading().take().is_some() })),
            "save" => read(body).and_then(|s: Save| self.save(s)),
            "pick-picture" => Ok(self.choose(D::choose_picture).map_or_else(cancelled, |p| { self.trust(&p); json!({ "path": p }) })),
            "picture" => return read(body).and_then(|a: At| { let p = a.path.unwrap_or_default(); if self.is_known(&p) { picture(&p, a.preview) } else { Err("it is on another computer".into()) } }).unwrap_or_else(|e| Reply::error(404, &e)),
            "export" => read(body).map(|e: export::Export| self.plan_export(&e)),
            "print-settings" => self.keep_print(body),
            "reveal" => read(body).map(|a: At| { if let Some(p) = a.path { self.desktop.reveal(&p); } json!({}) }),
            "window" => read(body).map(|w: Window| { self.desktop.window(w.action); if w.action == WindowAction::Show { update::arrived(self.desktop.program()); } json!({}) }),
            _ => match self.games(path, body).or_else(|| self.services(path, body)).or_else(|| self.accounts(path, body)).or_else(|| self.owners(path, body)).or_else(|| self.system(path, body)) { Some(r) => r, None => return Reply::error(404, "unknown request") },
        };
        res.map_or_else(|e| Reply::error(422, &e), |v| Reply::json(&v))
    }

    fn start(&self) -> Result<Value, String> {
        let mut v = shown(&self.session(), vec![])?;
        v["again"] = self.started.swap(true, Ordering::Relaxed).into();
        v["waiting"] = json!(self.waiting.lock().unwrap_or_else(|e| e.into_inner()).take());
        v["version"] = env!("CARGO_PKG_VERSION").into();
        v["program"] = system::now(&storage::program::Program::begin());
        v["defaults"] = serde_json::to_value(Profile::default()).map_err(|e| e.to_string())?;
        v["catalog"] = serde_json::to_value(Catalog::load()).map_err(|e| e.to_string())?;
        let games = registry();
        v["games"] = json!({ "list": games.games, "common": games.common, "own": games.own, "classes": CLASSES, "platforms": PLATFORMS, "disciplines": DISCIPLINES, "limits": LIMITS, "guides": guides() });
        v["print"] = json!(export::print_settings());
        Ok(v)
    }

    /// Reading can take long when another computer does not answer. The person may stop it, and then the card stays as it is.
    /// Profiles are passed around, and one could make this PC introduce itself to a stranger's. So nothing is opened before
    /// the person has answered `unknown`.
    fn open(&self, Open { path, visit }: Open) -> Result<Value, String> {
        static NUMBER: AtomicU64 = AtomicU64::new(0);
        let number = NUMBER.fetch_add(1, Ordering::Relaxed);
        *self.reading() = Some(number);
        self.trust(&path);
        let unknown = RefCell::new(Vec::new());
        let found = Session::read(&path, |picture| {
            let Some(computer) = storage::other_computer(picture) else { return true };
            if visit.as_ref().is_some_and(|v| v.contains(&computer)) { self.trust(picture); }
            let go = self.known().contains(&computer);
            if !go && !unknown.borrow().contains(&computer) { unknown.borrow_mut().push(computer); }
            go
        });
        let mut reading = self.reading();
        if *reading != Some(number) { return Ok(cancelled()); }
        *reading = None;
        let (found, notes) = found.map_err(|e| format!("{} could not be opened: {e}.", name(&path)))?;
        if visit.is_none() && !unknown.borrow().is_empty() { return Ok(json!({ "unknown": unknown.take() })); }
        let (mut now, carried, by_games) = (self.session(), found.carried.clone(), found.by_games);
        storage::profiles::remember(&path, &found.name());
        now.opened(path, found);
        let mut v = shown(&now, notes)?;
        if let Some(n) = carried { (v["carried"], v["byGames"]) = (json!(n), json!(by_games)); }
        Ok(v)
    }

    fn save(&self, s: Save) -> Result<Value, String> {
        let profile = s.profile.tidy();
        let (known, racer, was, card) = {
            let mut now = self.session();
            now.sync(profile.clone(), s.view, s.racer);
            (now.file.clone(), now.racer.clone(), now.prints, now.card)
        };
        let home = known.clone();
        let path = match known {
            Some(f) if !s.ask => {
                // changed by another program since it was opened here; a file that is gone is simply written again
                if !s.replace && Session::changed_outside(&f, was) { return Ok(json!({ "changed": f })); }
                f
            }
            f => {
                let suggest = f.clone().unwrap_or_else(|| format!("{}.txt", file_name(&profile.name, "DriverProfile")).into());
                let Some(p) = self.choose(|d| d.choose_target(Target::Profile, &suggest)) else { return Ok(cancelled()) };
                // Windows asked about replacing the profile, not about the games that belong to it
                let games = companion(&p);
                let question = if f.as_ref() != Some(&p) { games.exists().then(|| format!("{} holds the games of the driver that was saved there. Replace it too?", name(&games))) }
                    else { Session::changed_outside(&p, was).then(|| format!("{} or its games were changed by another program since you opened or saved them here. Replace them?", name(&p))) };
                if question.is_some_and(|q| !self.desktop.confirm(&q)) { return Ok(cancelled()); }
                p
            }
        };
        // a games file that could not be read when it was opened is still there, and still someone's games
        let unread = was.unread && home.as_ref() == Some(&path);
        let alone = !companion(&path).exists();
        let (kept, aside) = Session::write(&path, &profile, &racer, unread).map_err(|e| format!("The profile was not saved: {e}."))?;
        let notes = aside.map(|a| format!("The earlier file with this driver's games could not be used. It was kept as {}", a.display())).into_iter().collect();
        let mut now = self.session();
        // another card came on screen while this one was written
        if now.card != card { return Ok(json!({ "file": path, "dirty": now.dirty(), "gone": true, "notes": notes })); }
        let (games, mark, file) = (companion(&path), now.mark(), path.clone());
        now.saved(path, &profile, &racer, kept);
        let mut v = shown(&now, notes)?;
        drop(now);
        storage::profiles::remember(&file, &profile.name);
        self.moved(&mark, &file);
        // the first time there are two files, the person should know that they belong together
        if alone && games.exists() { v["together"] = name(&games).into(); }
        Ok(v)
    }

    pub fn unsaved(&self) -> bool { self.session().dirty() }

    /// Saves the card as it last arrived here, for when the interface no longer answers. False when the person changes their mind.
    pub fn rescue(&self) -> Result<bool, String> {
        let (profile, view) = { let now = self.session(); (now.profile.clone(), now.view) };
        self.save(Save { profile, view, racer: None, ask: false, replace: true }).map(|v| v.get("cancelled").is_none())
    }
}

/// What a request held is not repeated anywhere, because it can be a key.
fn read<'a, T: Deserialize<'a>>(body: &'a [u8]) -> Result<T, String> { serde_json::from_slice(body).map_err(|e| { eprintln!("bad request: {:?} in column {}", e.classify(), e.column()); "Something went wrong inside StatRacers. Please try again.".to_string() }) }

fn shown(s: &Session, notes: Vec<String>) -> Result<Value, String> { serde_json::to_value(s.shown(notes)).map_err(|e| e.to_string()) }

fn cancelled() -> Value { json!({ "cancelled": true }) }

fn name(p: &Path) -> String { p.file_name().unwrap_or(p.as_os_str()).to_string_lossy().into_owned() }

fn with_ending(p: &Path, end: &str) -> PathBuf { let mut s = p.as_os_str().to_owned(); s.push(end); s.into() }

/// A name Windows accepts for a file, or `usual` when nothing is left of it.
fn file_name(s: &str, usual: &str) -> String {
    let s: String = s.chars().map(|c| if c.is_control() || "<>:\"/\\|?*".contains(c) { ' ' } else { c }).collect();
    let s = s.trim().trim_end_matches('.').to_string();
    if s.is_empty() { usual.into() } else { s }
}

/// The picture as it is on disk; the interface decodes it.
fn picture(path: &Path, preview: bool) -> Result<Reply, String> {
    let known = path.extension().and_then(|e| e.to_str()).map(str::to_ascii_lowercase).filter(|e| PICTURE_TYPES.contains(&e.as_str()) || (preview && matches!(e.as_str(), "bmp" | "gif")));
    let Some(kind) = known else { return Err("StatRacers can use PNG, JPG and WebP pictures.".into()) };
    let size = std::fs::metadata(path).map_err(|e| storage::plain(&e))?.len();
    if size > PICTURE_LIMIT { return Err("the file is too large".into()); }
    let mime = match kind.as_str() { "png" => "image/png", "webp" => "image/webp", "bmp" => "image/bmp", "gif" => "image/gif", _ => "image/jpeg" };
    Ok(Reply { status: 200, mime, body: std::fs::read(path).map_err(|e| storage::plain(&e))? })
}
