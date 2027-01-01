//! `profiles.json`: the driver profiles that were opened or saved here, so that a linked account can belong to one of them.
//! Only where each file is and whose it is; the profiles themselves are never touched.
use super::{other_computer, read_settings, read_text, write_settings};
use crate::model::profile::Profile;
use serde::{Deserialize, Serialize};
use std::{path::{Path, PathBuf}, sync::Mutex};

const FILE: &str = "profiles.json";
/// More drivers than this nobody chooses from.
const MOST: usize = 60;
/// A profile is a page of text. Anything bigger beside it is something else.
const LARGEST: u64 = 64 << 10;

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Known { pub path: PathBuf, /** The driver's name. */ pub name: String }

fn load() -> Vec<Known> { read_settings(FILE, false, |t| serde_json::from_str(t).ok()).unwrap_or_default() }

/// Windows makes no difference between capitals, takes both slashes, and still knows short names such as `CHRIST~1`.
pub fn same(a: &Path, b: &Path) -> bool {
    let plain = |p: &Path| p.to_string_lossy().replace('/', r"\").to_lowercase();
    let (x, y) = (plain(a), plain(b));
    let whole = |p: &Path| if other_computer(p).is_some() { None } else { p.canonicalize().ok() };
    x == y || ((x.contains('~') || y.contains('~')) && whole(a).is_some_and(|w| whole(b) == Some(w)))
}

/// Looking for a file on another computer would tell that computer who is asking, so it is taken to be there.
pub fn there(p: &Path) -> bool { other_computer(p).is_some() || p.is_file() }

/// This profile is the one that was used last.
pub fn remember(path: &Path, name: &str) {
    static ONE: Mutex<()> = Mutex::new(());
    let _one = ONE.lock().unwrap_or_else(|e| e.into_inner());
    let (before, new) = (load(), Known { path: path.into(), name: name.trim().into() });
    if before.first() == Some(&new) { return; }
    let list: Vec<Known> = std::iter::once(new).chain(before.into_iter().filter(|k| !same(&k.path, path) && there(&k.path))).take(MOST).collect();
    if let Ok(t) = serde_json::to_string_pretty(&list) { write_settings(FILE, &t); }
}

/// The profiles that are still there, the one used last first. Those in the folder of the open one count too: most people keep
/// their drivers together, and earlier versions did not write down what they opened.
pub fn all(open: Option<&Path>) -> Vec<Known> {
    let mut list: Vec<Known> = load().into_iter().filter(|k| there(&k.path)).collect();
    let folder = open.filter(|p| other_computer(p).is_none()).and_then(Path::parent);
    for f in folder.and_then(|d| std::fs::read_dir(d).ok()).into_iter().flatten().flatten().take(500) {
        let p = f.path();
        if list.len() >= MOST || !p.extension().is_some_and(|e| e.eq_ignore_ascii_case("txt")) || list.iter().any(|k| same(&k.path, &p)) || !f.metadata().is_ok_and(|m| m.is_file() && m.len() <= LARGEST) { continue; }
        if let Some(name) = read_text(&p).ok().and_then(|t| Profile::driver_of(&t)) { list.push(Known { path: p, name }); }
    }
    list
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_drivers_beside_the_open_one_count() {
        let d = std::env::temp_dir().join(format!("statracers-drivers-{}", std::process::id()));
        std::fs::create_dir_all(&d).unwrap();
        for (name, text) in [("Zoe.txt", Profile { name: "Zoe Field".into(), ..Profile::default() }.to_text()), ("Max.TXT", Profile { name: "Max Example".into(), ..Profile::default() }.to_text()), ("shopping.txt", "milk\nAge=26\n".into()), ("notes.md", Profile::default().to_text())] { std::fs::write(d.join(name), text).unwrap(); }
        let mut names: Vec<String> = all(Some(&d.join("Zoe.txt"))).into_iter().filter(|k| k.path.starts_with(&d)).map(|k| k.name).collect();
        names.sort();
        assert_eq!(names, ["Max Example", "Zoe Field"]);
        assert!(all(None).iter().all(|k| !k.path.starts_with(&d)));
        std::fs::remove_dir_all(d).unwrap();
    }

    #[test]
    fn one_file_has_many_spellings() {
        assert!(same(Path::new(r"C:\Drivers\Zoe.txt"), Path::new("c:/drivers/ZOE.txt")) && !same(Path::new(r"C:\Zoe.txt"), Path::new(r"D:\Zoe.txt")));
        // the same file by its short name, where Windows makes them
        let long = std::env::temp_dir().canonicalize().unwrap();
        assert!(!std::env::temp_dir().to_string_lossy().contains('~') || same(&std::env::temp_dir(), &long));
        assert!(there(Path::new(r"\\nas\drivers\zoe.txt")) && !there(Path::new(r"C:\nobody\is\here.txt")));
    }
}
