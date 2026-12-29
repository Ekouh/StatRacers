//! The conversation between the interface and the program: small JSON requests, answered here.
//! File windows and the program window sit behind `Desktop`, so every workflow can be tested without a screen.
use crate::{model::{catalog::Catalog, look::View, profile::Profile}, session::Session, storage};
use serde::Deserialize;
use serde_json::{json, Value};
use std::{cell::RefCell, collections::HashSet, path::{Path, PathBuf}};
use std::{sync::{atomic::{AtomicBool, AtomicU64, Ordering}, Mutex, MutexGuard, TryLockError}, time::Duration};

/// What only the real program can do: ask for files and manage the window.
pub trait Desktop: Send + Sync {
    fn choose_profile(&self, near: Option<&Path>) -> Option<PathBuf>;
    fn choose_picture(&self) -> Option<PathBuf>;
    /// Asks where to save; `suggest` is a file name, with its folder when that is known.
    fn choose_target(&self, kind: Target, suggest: &Path) -> Option<PathBuf>;
    fn confirm(&self, question: &str) -> bool;
    fn window(&self, what: WindowAction);
    fn reveal(&self, file: &Path);
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Target { Profile, Picture }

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
    targets: Mutex<Vec<PathBuf>>,
}

#[derive(Deserialize)]
struct OnScreen { profile: Profile, view: View }

#[derive(Deserialize)]
struct Save { profile: Profile, view: View, #[serde(default)] ask: bool, #[serde(default)] replace: bool }

/// `visit` names the unknown computers the person has allowed pictures to be loaded from; it is missing until they were asked.
#[derive(Deserialize)]
struct Open { path: PathBuf, visit: Option<Vec<String>> }

#[derive(Default, Deserialize)]
struct At { path: Option<PathBuf> }

#[derive(Deserialize)]
struct Export { name: String, sides: usize }

#[derive(Deserialize)]
struct Window { action: WindowAction }

/// Largest picture file that is read. Anything bigger is a mistake, and would only make the program hang.
const PICTURE_LIMIT: u64 = 150 << 20;
pub const PICTURE_TYPES: [&str; 4] = ["png", "jpg", "jpeg", "webp"];

impl<D: Desktop> Api<D> {
    /// `file` is a profile dragged onto the program.
    pub fn new(desktop: D, file: Option<&Path>) -> Self {
        Self { session: Mutex::new(Session::start()), desktop, asking: Mutex::default(), known: Mutex::default(), started: AtomicBool::new(false), waiting: Mutex::new(file.map(Path::to_path_buf)), reading: Mutex::default(), targets: Mutex::default() }
    }

    /// A file the person chose: pictures from the computer it is on are welcome.
    pub fn trust(&self, chosen: &Path) { if let Some(c) = storage::other_computer(chosen) { self.known().insert(c); } }

    fn known(&self) -> MutexGuard<'_, HashSet<String>> { self.known.lock().unwrap_or_else(|e| e.into_inner()) }

    fn is_known(&self, file: &Path) -> bool { storage::other_computer(file).is_none_or(|c| self.known().contains(&c)) }

    fn reading(&self) -> MutexGuard<'_, Option<u64>> { self.reading.lock().unwrap_or_else(|e| e.into_inner()) }

    /// Shows a file window, unless one is open already. Windows needs a moment to put one away, so a request that comes
    /// right after closing it waits for that moment instead of being ignored.
    fn choose(&self, window: impl FnOnce(&D) -> Option<PathBuf>) -> Option<PathBuf> {
        for _ in 0..30 {
            let _only = match self.asking.try_lock() { Ok(g) => g, Err(TryLockError::Poisoned(e)) => e.into_inner(), Err(TryLockError::WouldBlock) => { std::thread::sleep(Duration::from_millis(25)); continue } };
            return window(&self.desktop);
        }
        None
    }

    fn session(&self) -> MutexGuard<'_, Session> { self.session.lock().unwrap_or_else(|e| e.into_inner()) }

    /// Writes down anything that is still waiting. Called when the program ends.
    pub fn finish(&self) { self.session().keep_look(); }

    /// Answers one request. `path` starts after `/api/`.
    pub fn handle(&self, path: &str, body: &[u8]) -> Reply {
        if let Some(n) = path.strip_prefix("export/") { return self.write_export(n, body); }
        let res = match path {
            "start" => self.start(),
            "sync" => read(body).map(|s: OnScreen| { let mut now = self.session(); now.sync(s.profile, s.view); json!({ "dirty": now.dirty() }) }),
            "new" => { let mut now = self.session(); now.new_card(); shown(&now, vec![]) }
            "pick-profile" => { let near = self.session().file.clone(); Ok(self.choose(|d| d.choose_profile(near.as_deref())).map_or_else(cancelled, |p| json!({ "path": p }))) }
            "open" => read(body).and_then(|o: Open| self.open(o)),
            // says whether there was still something to stop; if not, the profile is on the card already
            "stop-opening" => Ok(json!({ "stopped": self.reading().take().is_some() })),
            "save" => read(body).and_then(|s: Save| self.save(s)),
            "pick-picture" => Ok(self.choose(D::choose_picture).map_or_else(cancelled, |p| { self.trust(&p); json!({ "path": p }) })),
            "picture" => return read(body).and_then(|a: At| { let p = a.path.unwrap_or_default(); if self.is_known(&p) { picture(&p) } else { Err("it is on another computer".into()) } }).unwrap_or_else(|e| Reply::error(404, &e)),
            "export" => read(body).map(|e: Export| self.plan_export(&e)),
            "reveal" => read(body).map(|a: At| { if let Some(p) = a.path { self.desktop.reveal(&p); } json!({}) }),
            "window" => read(body).map(|w: Window| { self.desktop.window(w.action); json!({}) }),
            _ => return Reply::error(404, "unknown request"),
        };
        res.map_or_else(|e| Reply::error(422, &e), |v| Reply::json(&v))
    }

    fn start(&self) -> Result<Value, String> {
        let mut v = shown(&self.session(), vec![])?;
        v["again"] = self.started.swap(true, Ordering::Relaxed).into();
        v["waiting"] = json!(self.waiting.lock().unwrap_or_else(|e| e.into_inner()).take());
        v["version"] = env!("CARGO_PKG_VERSION").into();
        v["defaults"] = serde_json::to_value(Profile::default()).map_err(|e| e.to_string())?;
        v["catalog"] = serde_json::to_value(Catalog::load()).map_err(|e| e.to_string())?;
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
        let (unknown, print) = (RefCell::new(Vec::new()), storage::print(&path));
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
        let (profile, notes) = found.map_err(|e| format!("{} could not be opened: {e}.", name(&path)))?;
        if visit.is_none() && !unknown.borrow().is_empty() { return Ok(json!({ "unknown": unknown.take() })); }
        let mut now = self.session();
        now.opened(path, print, profile);
        shown(&now, notes)
    }

    fn save(&self, s: Save) -> Result<Value, String> {
        let profile = s.profile.tidy();
        let (known, print) = {
            let mut now = self.session();
            now.sync(profile.clone(), s.view);
            (now.file.clone(), now.print)
        };
        let path = match known {
            Some(f) if !s.ask => {
                // changed by another program since it was opened here; a file that is gone is simply written again
                if !s.replace && storage::print(&f).is_some_and(|p| Some(p) != print) { return Ok(json!({ "changed": f })); }
                f
            }
            f => {
                let suggest = f.unwrap_or_else(|| format!("{}.txt", file_name(&profile.name, "DriverProfile")).into());
                match self.choose(|d| d.choose_target(Target::Profile, &suggest)) { Some(p) => p, None => return Ok(cancelled()) }
            }
        };
        let text = profile.to_text();
        storage::write_safely(&path, text.as_bytes()).map_err(|e| format!("The profile was not saved: {e}."))?;
        let mut now = self.session();
        now.saved(path, Some(storage::print_of(text.as_bytes())), profile);
        shown(&now, vec![])
    }

    pub fn unsaved(&self) -> bool { self.session().dirty() }

    /// Saves the card as it last arrived here, for when the interface no longer answers. False when the person changes their mind.
    pub fn rescue(&self) -> Result<bool, String> {
        let (profile, view) = { let now = self.session(); (now.profile.clone(), now.view) };
        self.save(Save { profile, view, ask: false, replace: true }).map(|v| v.get("cancelled").is_none())
    }

    /// Asks where the pictures go. They are drawn only after the person has chosen, then arrive one by one.
    fn plan_export(&self, e: &Export) -> Value {
        let folder = self.session().file.as_ref().and_then(|f| f.parent().map(Path::to_path_buf)).unwrap_or_default();
        let Some(path) = self.choose(|d| d.choose_target(Target::Picture, &folder.join(format!("{}.png", file_name(&e.name, "DriverCard"))))) else { return cancelled() };
        let path = if path.extension().is_some_and(|x| x.eq_ignore_ascii_case("png")) { path } else { with_ending(&path, ".png") };
        let files = if e.sides < 2 { vec![path] } else {
            let base = path.with_extension("");
            let files = vec![with_ending(&base, "-front.png"), with_ending(&base, "-back.png")];
            // the file window asked about the name that was typed, not about these two
            let there: Vec<_> = files.iter().filter(|f| f.exists()).map(|f| name(f)).collect();
            if !there.is_empty() && !self.desktop.confirm(&format!("{} already in this folder. Replace?", if there.len() == 1 { format!("{} is", there[0]) } else { format!("{} are", there.join(" and ")) })) { return cancelled(); }
            files
        };
        let v = json!({ "files": files });
        *self.targets.lock().unwrap_or_else(|e| e.into_inner()) = files;
        v
    }

    fn write_export(&self, n: &str, png: &[u8]) -> Reply {
        let target = n.parse::<usize>().ok().and_then(|n| self.targets.lock().unwrap_or_else(|e| e.into_inner()).get(n).cloned());
        let Some(target) = target else { return Reply::error(404, "no file was chosen for this picture") };
        if !png.starts_with(b"\x89PNG") { return Reply::error(422, "The picture could not be drawn."); }
        match storage::write_safely(&target, &for_print(png)) { Ok(()) => Reply::json(&json!({})), Err(e) => Reply::error(422, &format!("The picture was not exported: {e}.")) }
    }
}

fn read<'a, T: Deserialize<'a>>(body: &'a [u8]) -> Result<T, String> { serde_json::from_slice(body).map_err(|e| format!("bad request: {e}")) }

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

/// Dots per metre at 600 dots per inch: the Trading Card then prints at its real 2.5 x 3.5 inches.
const DENSITY: u32 = 23_622;

/// Adds the print size to a PNG, right after its header.
fn for_print(png: &[u8]) -> Vec<u8> {
    const HEADER: usize = 33;
    if png.len() < HEADER || png[HEADER..].windows(4).take(5).any(|w| w == b"pHYs") { return png.to_vec(); }
    let mut chunk = b"pHYs".to_vec();
    chunk.extend(DENSITY.to_be_bytes());
    chunk.extend(DENSITY.to_be_bytes());
    chunk.push(1);
    let check = !chunk.iter().fold(!0_u32, |c, b| (0..8).fold(c ^ u32::from(*b), |c, _| if c & 1 == 1 { c >> 1 ^ 0xEDB8_8320 } else { c >> 1 }));
    [&png[..HEADER], &(chunk.len() as u32 - 4).to_be_bytes(), &chunk, &check.to_be_bytes(), &png[HEADER..]].concat()
}

/// The picture as it is on disk; the interface decodes it.
fn picture(path: &Path) -> Result<Reply, String> {
    let known = path.extension().and_then(|e| e.to_str()).map(str::to_ascii_lowercase).filter(|e| PICTURE_TYPES.contains(&e.as_str()));
    let Some(kind) = known else { return Err("StatRacers can use PNG, JPG and WebP pictures.".into()) };
    let size = std::fs::metadata(path).map_err(|e| storage::plain(&e))?.len();
    if size > PICTURE_LIMIT { return Err("the file is too large".into()); }
    let mime = match kind.as_str() { "png" => "image/png", "webp" => "image/webp", _ => "image/jpeg" };
    Ok(Reply { status: 200, mime, body: std::fs::read(path).map_err(|e| storage::plain(&e))? })
}
