//! StatRacers puts a newer version of itself in its own place. Windows lets a running program be renamed, so no second program is
//! needed: the new file is loaded beside the old one, checked, and swapped in by renaming. The old one stays as `….old.exe`. The new
//! version is started, and the old one closes only when that has come up; if it does not, everything is put back.
//! No administrator is needed, and nothing but these files is touched: cards and settings lie elsewhere.
use crate::{exe, online::{github::{self, Release}, http}, storage::{self, program::Program}, version};
use serde::Serialize;
use serde_json::{json, Value};
use std::{fs, io::{self, Read, Seek}, path::{Path, PathBuf}, process::Command, sync::{Arc, Mutex, MutexGuard}, thread::sleep, time::{Duration, Instant}};

/// How long the new version may take to show its window.
const PATIENCE: Duration = Duration::from_secs(40);

#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Stage { #[default] Idle, Downloading, Checking, Installing, /** The new file is in place and waits for a restart. */ Installed, Restarting, Failed }

/// What the interface shows. `done` and `total` in bytes.
#[derive(Clone, Debug, Default, Serialize)]
pub struct Now { pub stage: Stage, pub done: u64, pub total: u64, pub version: String, /** What went wrong. */ pub text: String }

/// The files of one StatRacers. Whatever its name is, it keeps it, so that shortcuts go on working.
#[derive(Clone, Debug)]
struct Place { running: PathBuf, program: PathBuf, part: PathBuf, backup: PathBuf }

impl Place {
    fn of(running: &Path) -> Self {
        let stem = running.file_stem().unwrap_or_default().to_string_lossy().to_string();
        // who starts the kept old version and updates it wants the program itself to be new
        let stem = stem.strip_suffix(".old").unwrap_or(&stem);
        let named = |end: &str| running.with_file_name(format!("{stem}{end}.exe"));
        Self { running: running.into(), program: named(""), part: named(".new"), backup: named(".old") }
    }

    /// The version that lies there now. Another window of StatRacers may have brought a newer one than the one that is running.
    fn there(&self) -> version::Version { fs::read(&self.program).ok().and_then(|f| exe::version(&f)).and_then(|v| version::read(&v)).map_or([0; 4], |v| v.0) }

    fn swap(&self) -> Result<(), String> {
        let keep = self.running != self.backup && self.program.exists();
        if keep { rename(&self.program, &self.backup).map_err(|e| if matches!(e.raw_os_error(), Some(5)) && self.backup.exists() { "Another StatRacers window is still open. Close it, then try again.".into() } else { words(&e) })?; }
        rename(&self.part, &self.program).map_err(|e| { if keep { let _ = rename(&self.backup, &self.program); } words(&e) })
    }

    /// The old version goes back to where it was.
    fn undo(&self) -> bool {
        let _ = fs::remove_file(&self.program);
        if self.running == self.backup { return true; }
        // a new one that still hangs somewhere can be moved, though not deleted
        if self.program.exists() && rename(&self.program, &self.part).is_err() { return false; }
        let back = rename(&self.backup, &self.program).is_ok();
        let _ = fs::remove_file(&self.part);
        back
    }
}

/// A virus scanner looks into every new program and holds it for a moment.
fn rename(from: &Path, to: &Path) -> io::Result<()> {
    for _ in 0..15 {
        match fs::rename(from, to) { Err(e) if matches!(e.raw_os_error(), Some(5 | 32 | 33)) => sleep(Duration::from_millis(200)), done => return done }
    }
    fs::rename(from, to)
}

fn words(e: &io::Error) -> String {
    match e.kind() {
        io::ErrorKind::PermissionDenied => "Windows does not let StatRacers change files in its own folder. Move StatRacers.exe to another folder, such as your desktop, or download the new version from the release page.".into(),
        _ => format!("The new version could not be put in place: {}.", storage::plain(e)),
    }
}

#[derive(Default)]
pub struct Update { now: Mutex<Now>, place: Mutex<Option<Place>>, /** Held while files change their names: the program must not end in the middle. */ swapping: Mutex<()> }

fn lock<T>(m: &Mutex<T>) -> MutexGuard<'_, T> { m.lock().unwrap_or_else(|e| e.into_inner()) }

impl Update {
    pub fn now(&self) -> Now { lock(&self.now).clone() }
    fn set(&self, f: impl FnOnce(&mut Now)) { f(&mut lock(&self.now)); }

    /// Begins, unless it has begun already. `known` is what GitHub said a moment ago. Returns at once; `now` tells how it goes.
    pub fn start(self: &Arc<Self>, running: &Path, known: Option<Release>) -> Now {
        {
            let mut now = lock(&self.now);
            if !matches!(now.stage, Stage::Idle | Stage::Failed) { return now.clone(); }
            *now = Now { stage: Stage::Downloading, total: known.as_ref().and_then(|r| r.file.as_ref()).map_or(0, |f| f.size), version: known.as_ref().map_or_else(String::new, |r| version::write(r.version)), ..Now::default() };
        }
        let (me, place) = (self.clone(), Place::of(running));
        *lock(&self.place) = Some(place.clone());
        std::thread::spawn(move || {
            let done = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| me.run(&place, known))).unwrap_or_else(|_| Err("Something went wrong inside StatRacers.".into()));
            me.set(|n| match done { Ok(()) => n.stage = Stage::Installed, Err(text) => { n.stage = Stage::Failed; n.text = if text.contains("Nothing was") { text } else { format!("{text} Nothing was changed.") }; } });
        });
        self.now()
    }

    fn run(&self, place: &Place, known: Option<Release>) -> Result<(), String> {
        let there = place.there();
        if there > version::this() && known.as_ref().is_none_or(|r| there >= r.version) {
            self.set(|n| n.version = version::write(there));
            return Ok(());
        }
        let release = match known { Some(r) => r, None => github::newest(0).map_err(|p| p.text)?.filter(|r| r.version > version::this()).ok_or("There is no newer version.")? };
        let file = release.file.clone().ok_or("This version has no file that StatRacers can check. Please download it from the release page.")?;
        self.set(|n| { n.version = version::write(release.version); n.total = file.size; });
        let cleared = |e: String| { let _ = fs::remove_file(&place.part); e };
        // what was checked is what is put in place: nobody else can open the file before that
        let mut new = self.load(place, &release.tag, file.size)?;
        self.set(|n| n.stage = Stage::Checking);
        let mut bytes = Vec::new();
        let read = new.sync_all().and_then(|()| new.rewind()).and_then(|()| new.read_to_end(&mut bytes)).map_err(|e| format!("The new version could not be read after loading: {}.", storage::plain(&e)));
        if let Err(e) = read.and_then(|_| check(&bytes, &release)) { drop(new); return Err(cleared(e)); }
        self.set(|n| n.stage = Stage::Installing);
        let _whole = lock(&self.swapping);
        drop(new);
        place.swap().map_err(cleared)?;
        Program::change(&[("updating", json!({ "from": version::TEXT, "to": version::write(release.version) }))]);
        Ok(())
    }

    /// Loads the new program beside the old one. An interrupted download is tried once more from the beginning.
    fn load(&self, place: &Place, tag: &str, size: u64) -> Result<fs::File, String> {
        let mut again = true;
        loop {
            // nobody else may open it meanwhile: a second window of StatRacers notices that, and no half file is ever started
            let mut to = open_alone(&place.part).map_err(|e| if matches!(e.raw_os_error(), Some(32 | 33)) { "Another StatRacers window is already loading this update.".into() } else { words(&e) })?;
            let got = http::download(&github::program_file(tag), &mut to, size, &github::may_load_from, &mut |n| self.set(|now| now.done = n));
            let Err(e) = got else { return Ok(to) };
            drop(to);
            let _ = fs::remove_file(&place.part);
            if !(again && matches!(e, crate::online::Trouble::Offline(_))) { return Err(e.text().replacen("It ", "GitHub ", 1)); }
            again = false;
            self.set(|n| n.done = 0);
            sleep(Duration::from_secs(1));
        }
    }

    /// Starts the new version and waits until it has come up. After `Ok` this one has to close. `file` is the card that is open.
    pub fn restart(&self, file: Option<&Path>) -> Result<(), String> {
        let Some(place) = lock(&self.place).clone() else { return Err("There is no update to start.".into()) };
        {
            let mut now = lock(&self.now);
            if now.stage != Stage::Installed { return Err("There is no update to start.".into()); }
            now.stage = Stage::Restarting;
        }
        // the new version takes this away when its window is there
        let to = self.now().version;
        Program::change(&[("updating", json!({ "from": version::TEXT, "to": to }))]);
        let begun = Command::new(&place.program).args(file).current_dir(place.program.parent().unwrap_or(Path::new("."))).spawn();
        let up = begun.is_ok_and(|mut new| {
            allow_to_front(new.id());
            let (start, mut gone) = (Instant::now(), 0);
            loop {
                // twice, because a file that is just being written can look empty
                gone = if arrived_from(&Program::load()).is_none() { gone + 1 } else { 0 };
                if gone == 2 { break true; }
                // it has ended again without ever having shown its window
                if let Ok(Some(_)) = new.try_wait() { break false; }
                // slow, but it is there: two windows are no harm, and the old version is kept
                if start.elapsed() > PATIENCE { break true; }
                sleep(Duration::from_millis(100));
            }
        });
        if up { return Ok(()); }
        let back = { let _whole = lock(&self.swapping); place.undo() };
        Program::change(&[("updating", Value::Null)]);
        let text = if back { format!("StatRacers {to} did not start on this PC, so {} is back in its place.", version::TEXT) } else { format!("StatRacers {to} did not start on this PC. The version you are using is kept beside it as {}.", place.backup.file_name().unwrap_or_default().to_string_lossy()) };
        self.set(|n| { n.stage = Stage::Failed; n.text.clone_from(&text); });
        Err(text)
    }

    /// Called when the program ends. Lets a swap come to its end, and never leaves the place of the program empty: a virus scanner
    /// may have taken the new one away.
    pub fn settle(&self) {
        let _whole = lock(&self.swapping);
        if let Some(p) = &*lock(&self.place) { if !p.program.exists() && p.backup.exists() && p.running != p.backup { let _ = rename(&p.backup, &p.program); } }
    }
}

/// From which version this one has just come, until `arrived` was called.
pub fn arrived_from(p: &Program) -> Option<String> {
    let (from, to) = p.updating()?;
    (!from.is_empty() && !to.is_empty()).then_some(from)
}

/// The window is there: the version before this one may close. Whatever an interrupted download has left is taken away.
pub fn arrived(running: Option<PathBuf>) {
    if Program::load().updating().is_some_and(|(_, to)| version::read(&to).is_some_and(|v| v.0 == version::this())) { Program::change(&[("updating", Value::Null)]); }
    // one that is just being loaded by another window cannot be deleted
    if let Some(r) = running { let part = Place::of(&r).part; if part != r { let _ = fs::remove_file(part); } }
}

/// Everything that can be known about the file before it is trusted: its size, its SHA-256 as GitHub has it, and what it says it is.
fn check(bytes: &[u8], release: &Release) -> Result<(), String> {
    const AGAIN: &str = "Nothing was changed. Please try again.";
    let want = release.file.as_ref().ok_or("This version has no file that StatRacers can check.")?;
    if bytes.len() as u64 != want.size { return Err(format!("The download was not complete. {AGAIN}")); }
    if sha256(bytes) != want.sha256 { return Err(format!("The downloaded file is damaged: its SHA-256 is not the one on GitHub. {AGAIN}")); }
    if !bytes.starts_with(b"MZ") || !exe::mentions(bytes, "StatRacers") || exe::updater(bytes) { return Err("The file on GitHub is not the StatRacers program. Nothing was changed.".into()); }
    match exe::version(bytes) {
        Some(v) if version::read(&v).is_some_and(|v| v.0 == release.version) => Ok(()),
        v => Err(format!("The file on GitHub is version {}, not {}. Nothing was changed.", v.unwrap_or_else(|| "unknown".into()), version::write(release.version))),
    }
}

#[cfg(windows)]
fn open_alone(path: &Path) -> io::Result<fs::File> { use std::os::windows::fs::OpenOptionsExt; fs::OpenOptions::new().read(true).write(true).create(true).truncate(true).share_mode(0).open(path) }
#[cfg(not(windows))]
fn open_alone(path: &Path) -> io::Result<fs::File> { fs::File::create(path) }

/// In small letters, as GitHub writes it.
#[cfg(windows)]
pub fn sha256(bytes: &[u8]) -> String {
    use windows_sys::Win32::Security::Cryptography::{BCryptHash, BCRYPT_SHA256_ALG_HANDLE};
    let mut out = [0u8; 32];
    let Ok(n) = u32::try_from(bytes.len()) else { return String::new() };
    // SAFETY: both buffers are as long as is said
    let fine = unsafe { BCryptHash(BCRYPT_SHA256_ALG_HANDLE, std::ptr::null(), 0, bytes.as_ptr(), n, out.as_mut_ptr(), 32) } == 0;
    if fine { out.iter().map(|b| format!("{b:02x}")).collect() } else { String::new() }
}
#[cfg(not(windows))]
pub fn sha256(_: &[u8]) -> String { String::new() }

/// Windows only lets the program in front bring another one there.
#[cfg(windows)]
fn allow_to_front(process: u32) {
    // SAFETY: a plain call with a number
    unsafe { windows_sys::Win32::UI::WindowsAndMessaging::AllowSetForegroundWindow(process) };
}
#[cfg(not(windows))]
fn allow_to_front(_: u32) {}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::exe::wide;
    use crate::online::github::File;

    fn folder(name: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("statracers-update-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&d);
        fs::create_dir_all(&d).unwrap();
        d
    }
    fn files(d: &Path) -> Vec<String> {
        let mut v: Vec<_> = fs::read_dir(d).unwrap().map(|e| { let e = e.unwrap(); format!("{}={}", e.file_name().to_string_lossy(), fs::read_to_string(e.path()).unwrap()) }).collect();
        v.sort();
        v
    }
    fn program(says: &str, v: &str) -> Vec<u8> { [&b"MZ "[..], says.as_bytes(), &wide("FileVersion\0"), &[0, 0], &wide(v), &[0, 0]].concat() }

    #[test]
    fn the_sum_is_the_usual_one() {
        assert_eq!(sha256(b"abc"), "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad");
        assert_eq!(sha256(b""), "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855");
    }

    #[test]
    fn a_program_keeps_its_name_and_only_one_old_version_stays() {
        for (running, left) in [("StatRacers.exe", ["StatRacers.exe=new", "StatRacers.old.exe=mine"]), ("My cards (1).exe", ["My cards (1).exe=new", "My cards (1).old.exe=mine"])] {
            let d = folder("names");
            let p = Place::of(&d.join(running));
            fs::write(&p.running, "mine").unwrap();
            fs::write(&p.backup, "from long ago").unwrap();
            fs::write(&p.part, "new").unwrap();
            p.swap().unwrap();
            assert_eq!(files(&d), left);
            assert!(p.undo());
            assert_eq!(files(&d), [format!("{running}=mine")]);
            fs::remove_dir_all(d).unwrap();
        }
    }

    #[test]
    fn who_runs_the_kept_version_gets_a_new_program_and_keeps_it() {
        let d = folder("kept");
        let p = Place::of(&d.join("StatRacers.old.exe"));
        for (f, t) in [(&p.running, "mine"), (&d.join("StatRacers.exe"), "broken"), (&p.part, "new")] { fs::write(f, t).unwrap(); }
        p.swap().unwrap();
        assert_eq!(files(&d), ["StatRacers.exe=new", "StatRacers.old.exe=mine"]);
        assert!(p.undo());
        assert_eq!(files(&d), ["StatRacers.old.exe=mine"]);
        fs::remove_dir_all(d).unwrap();
    }

    #[test]
    fn without_a_new_file_the_old_one_stays_where_it_is() {
        let d = folder("missing");
        let p = Place::of(&d.join("StatRacers.exe"));
        fs::write(&p.running, "mine").unwrap();
        assert!(p.swap().is_err());
        assert_eq!(files(&d), ["StatRacers.exe=mine"]);
        // and one that goes away while the program runs is replaced by the one before it when it ends
        fs::write(&p.part, "new").unwrap();
        p.swap().unwrap();
        fs::remove_file(&p.program).unwrap();
        let u = Update::default();
        *lock(&u.place) = Some(p);
        u.settle();
        assert_eq!(files(&d), ["StatRacers.exe=mine"]);
        fs::remove_dir_all(d).unwrap();
    }

    #[test]
    fn only_the_right_file_passes() {
        let of = |b: &[u8], sum: &str, size: usize| { check(b, &Release { version: [3, 0, 1, 0], file: Some(File { size: size as u64, sha256: sum.into() }), ..Release::default() }) };
        let good = program("StatRacers", "3.0.1");
        assert_eq!(of(&good, &sha256(&good), good.len()), Ok(()));
        let damaged = of(&good, &sha256(b"other"), good.len()).unwrap_err();
        assert!(damaged.contains("damaged"), "{damaged}");
        assert!(of(&good, &sha256(&good), good.len() + 1).unwrap_err().contains("not complete"));
        for (b, why) in [(program("StatRacers", "2.9.0"), "version 2.9.0, not 3.0.1"), (program("Some game", "3.0.1"), "not the StatRacers program"), ([program("StatRacers", "3.0.1"), wide("StatRacers Updater")].concat(), "not the StatRacers program"), (b"<html>StatRacers".to_vec(), "not the StatRacers program"), (b"MZ StatRacers".to_vec(), "version unknown")] {
            let said = of(&b, &sha256(&b), b.len()).unwrap_err();
            assert!(said.contains(why), "{said}");
        }
    }
}
