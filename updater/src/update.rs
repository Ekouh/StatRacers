//! Swapping the program file. Nothing here talks to the person, so all of it can be tested.
use std::{fs, io, path::{Path, PathBuf}};

/// The last two are the names used before the program was called StatRacers.
const NAMES: [&str; 3] = ["StatRacers.exe", "driver-card.exe", "Driver card stat.exe"];

#[derive(Debug, PartialEq)]
pub enum Refusal {
    /// The program is open, or another program holds the file.
    Open,
    NotStatRacers,
    TheUpdater,
    /// The program there is newer than the one this updater carries. Its version.
    Newer(String),
    /// Anything else, in Windows' own words. The old program is still in place.
    Failed(String),
}

/// StatRacers in the updater's own folder.
pub fn find(folder: &Path) -> Option<PathBuf> { NAMES.iter().map(|n| folder.join(n)).find(|p| p.is_file()) }

fn mentions(file: &[u8], name: &str) -> bool {
    // file details are stored with two bytes for each letter
    [name.as_bytes(), &wide(name)].iter().any(|n| file.windows(n.len()).any(|w| w == *n))
}

fn wide(s: &str) -> Vec<u8> { s.encode_utf16().flat_map(u16::to_le_bytes).collect() }

/// The version in a program's file details, such as 2.0.0.
fn version(file: &[u8]) -> Option<String> {
    let name = wide("FileVersion\0");
    let at = file.windows(name.len()).rposition(|w| w == name)? + name.len();
    let letters = file[at..].as_chunks::<2>().0.iter().map(|c| u16::from_le_bytes(*c)).skip_while(|c| *c == 0).take(24).take_while(|c| *c != 0);
    let found = String::from_utf16_lossy(&letters.collect::<Vec<_>>());
    (!found.is_empty() && found.split('.').all(|n| n.parse::<u32>().is_ok())).then_some(found)
}

/// Whether version `a` came out after version `b`.
fn after(a: &str, b: &str) -> bool {
    let parts = |v: &str| { let mut n: Vec<u32> = v.split('.').map(|n| n.parse().unwrap_or(0)).collect(); n.resize(4, 0); n };
    parts(a) > parts(b)
}

/// Looks at the file itself, so that no other program is ever replaced by mistake.
fn check(old: &Path) -> Result<(), Refusal> {
    let bytes = fs::read(old).map_err(|e| failed(&e))?;
    if !bytes.starts_with(b"MZ") { return Err(Refusal::NotStatRacers); }
    if mentions(&bytes, "StatRacers Updater") { return Err(Refusal::TheUpdater); }
    if !["StatRacers", "Driver Card Creator", "driver-card"].iter().any(|n| mentions(&bytes, n)) { return Err(Refusal::NotStatRacers); }
    match version(&bytes) { Some(v) if after(&v, env!("CARGO_PKG_VERSION")) => Err(Refusal::Newer(v)), _ => Ok(()) }
}

fn failed(e: &io::Error) -> Refusal {
    // 32 and 33: in use by another process
    if matches!(e.raw_os_error(), Some(32 | 33)) { Refusal::Open } else { Refusal::Failed(e.to_string()) }
}

pub struct Updated { pub program: PathBuf, pub renamed: bool }

/// Puts `new` where `old` is, under today's name. The old program stays beside it as `….old.exe`.
/// The new file is written and checked before the old one is touched.
pub fn replace(old: &Path, new: &[u8]) -> Result<Updated, Refusal> {
    check(old)?;
    // Windows lets a running program be renamed, but not written to: this is how an open one is noticed
    fs::OpenOptions::new().write(true).open(old).map_err(|e| failed(&e))?;
    let (program, part, backup) = (old.with_file_name("StatRacers.exe"), old.with_file_name("StatRacers.new.exe"), old.with_extension("old.exe"));
    let written = fs::write(&part, new).and_then(|()| if fs::read(&part)? == new { Ok(()) } else { Err(io::Error::other("the new file did not read back correctly")) });
    // an old name was chosen, but there is a StatRacers.exe beside it as well: that one is kept too
    let other = (program != old && program.exists()).then(|| program.with_extension("old.exe"));
    let swapped = written.and_then(|()| other.as_ref().map_or(Ok(()), |o| fs::rename(&program, o))).and_then(|()| {
        fs::rename(old, &backup).and_then(|()| fs::rename(&part, &program).inspect_err(|_| { let _ = fs::rename(&backup, old); })).inspect_err(|_| { if let Some(o) = &other { let _ = fs::rename(o, &program); } })
    });
    if let Err(e) = swapped {
        let _ = fs::remove_file(&part);
        return Err(failed(&e));
    }
    Ok(Updated { renamed: program != old, program })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn folder(name: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("statracers-updater-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&d);
        fs::create_dir_all(&d).unwrap();
        d
    }
    fn files(d: &Path) -> Vec<String> {
        let mut v: Vec<_> = fs::read_dir(d).unwrap().map(|e| e.unwrap().file_name().into_string().unwrap()).collect();
        v.sort();
        v
    }

    #[test]
    fn a_newer_program_is_never_replaced_by_an_older_one() {
        let d = folder("newer");
        let made = |v: &str| [&b"MZ StatRacers"[..], &wide("FileVersion\0"), &[0, 0], &wide(v), &[0, 0]].concat();
        let old = d.join("StatRacers.exe");
        fs::write(&old, made("99.0.1")).unwrap();
        assert_eq!(replace(&old, b"MZ new").err(), Some(Refusal::Newer("99.0.1".into())));
        assert_eq!(fs::read(&old).unwrap(), made("99.0.1"));
        for v in ["1.0.2", "0.9.0.0", env!("CARGO_PKG_VERSION"), "words"] {
            fs::write(&old, made(v)).unwrap();
            assert!(replace(&old, b"MZ new").is_ok(), "{v}");
        }
    }

    #[test]
    fn a_second_statracers_beside_an_old_name_is_kept_too() {
        let d = folder("second");
        fs::write(d.join("driver-card.exe"), b"MZ StatRacers old").unwrap();
        fs::write(d.join("StatRacers.exe"), b"MZ StatRacers mine").unwrap();
        assert!(replace(&d.join("driver-card.exe"), b"MZ new").is_ok());
        assert_eq!(files(&d), ["StatRacers.exe", "StatRacers.old.exe", "driver-card.old.exe"]);
        assert_eq!((fs::read(d.join("StatRacers.exe")).unwrap(), fs::read(d.join("StatRacers.old.exe")).unwrap()), (b"MZ new".to_vec(), b"MZ StatRacers mine".to_vec()));
        fs::remove_dir_all(d).unwrap();
    }

    #[test]
    fn the_old_program_becomes_the_backup() {
        let d = folder("swap");
        fs::write(d.join("StatRacers.exe"), b"MZ old StatRacers").unwrap();
        for new in [&b"MZ new StatRacers"[..], b"MZ newer StatRacers"] {
            let u = replace(&find(&d).unwrap(), new).unwrap();
            assert!(!u.renamed);
            assert_eq!(fs::read(d.join("StatRacers.exe")).unwrap(), new);
        }
        assert_eq!(files(&d), ["StatRacers.exe", "StatRacers.old.exe"]);
        assert_eq!(fs::read(d.join("StatRacers.old.exe")).unwrap(), b"MZ new StatRacers");
        fs::remove_dir_all(d).unwrap();
    }

    #[test]
    fn older_names_become_statracers() {
        let d = folder("names");
        fs::write(d.join("Driver card stat.exe"), b"MZ driver-card").unwrap();
        fs::write(d.join("driver-card.exe"), b"MZ Driver Card Creator").unwrap();
        let old = find(&d).unwrap();
        assert_eq!(old, d.join("driver-card.exe"));
        assert!(replace(&old, b"MZ StatRacers").unwrap().renamed);
        assert_eq!(files(&d), ["Driver card stat.exe", "StatRacers.exe", "driver-card.old.exe"]);
        fs::remove_dir_all(d).unwrap();
    }

    #[test]
    fn other_files_are_never_touched() {
        let d = folder("others");
        for (text, why) in [(&b"MZ some game"[..], Refusal::NotStatRacers), (b"StatRacers, but a text", Refusal::NotStatRacers), (b"MZ StatRacers StatRacers Updater", Refusal::TheUpdater)] {
            let f = d.join("chosen.exe");
            fs::write(&f, text).unwrap();
            assert_eq!(replace(&f, b"MZ new").err(), Some(why));
            assert_eq!(fs::read(&f).unwrap(), text);
        }
        let wide: Vec<u8> = b"MZ".iter().copied().chain("StatRacers".encode_utf16().flat_map(u16::to_le_bytes)).collect();
        assert!(mentions(&wide, "StatRacers"));
        assert_eq!(files(&d), ["chosen.exe"]);
        fs::remove_dir_all(d).unwrap();
    }

    #[cfg(windows)]
    #[test]
    fn an_open_program_is_noticed_and_left_alone() {
        use std::os::windows::fs::OpenOptionsExt;
        let d = folder("open");
        let f = d.join("StatRacers.exe");
        fs::write(&f, b"MZ old StatRacers").unwrap();
        // others may read and rename it, but not write: as with a running program
        let held = fs::OpenOptions::new().read(true).share_mode(1 | 4).open(&f).unwrap();
        assert_eq!(replace(&f, b"MZ new").err(), Some(Refusal::Open));
        drop(held);
        assert_eq!((files(&d), fs::read(&f).unwrap()), (vec!["StatRacers.exe".to_string()], b"MZ old StatRacers".to_vec()));
        fs::remove_dir_all(d).unwrap();
    }

    #[test]
    fn a_read_only_program_stays() {
        let d = folder("readonly");
        let f = d.join("StatRacers.exe");
        fs::write(&f, b"MZ old StatRacers").unwrap();
        let mut may = fs::metadata(&f).unwrap().permissions();
        may.set_readonly(true);
        fs::set_permissions(&f, may.clone()).unwrap();
        assert!(matches!(replace(&f, b"MZ new").err(), Some(Refusal::Failed(_))));
        assert_eq!(files(&d), ["StatRacers.exe"]);
        #[allow(clippy::permissions_set_readonly_false)]
        may.set_readonly(false);
        fs::set_permissions(&f, may).unwrap();
        fs::remove_dir_all(d).unwrap();
    }
}
