//! Reading and writing files so that nothing is ever half written or silently lost.
pub mod clock;
pub mod folders;
pub mod mark;
pub mod pc;
pub mod place;
pub mod profiles;
pub mod program;
use std::{fs, hash::Hasher, io::{self, Write}, path::{Component, Path, PathBuf}, sync::atomic::{AtomicU32, Ordering}};

/// `%APPDATA%\<app>\<name>`. Settings live away from the program, so updates never touch them.
fn settings(app: &str, name: &str) -> Option<PathBuf> { Some(PathBuf::from(std::env::var_os("APPDATA")?).join(app).join(name)) }

/// A settings file of StatRacers.
pub fn settings_file(name: &str) -> Option<PathBuf> { settings("StatRacers", name) }

/// The first settings file that `parse` can use. `old_names` also looks where version 0.14 and earlier kept it.
pub fn read_settings<T>(name: &str, old_names: bool, parse: impl Fn(&str) -> Option<T>) -> Option<T> {
    let old = if old_names { settings("Driver Card Creator", name) } else { None };
    [settings_file(name), old].into_iter().flatten().find_map(|f| parse(&read_text(&f).ok()?))
}

/// Where the web view keeps its own cache: never beside the program.
pub fn cache_dir() -> Option<PathBuf> { Some(PathBuf::from(std::env::var_os("LOCALAPPDATA")?).join("StatRacers").join("WebView2")) }

/// Writes beside the target, checks it, then swaps it in: a failed save never damages an older file.
pub fn write_safely(path: &Path, bytes: &[u8]) -> Result<(), String> {
    // a name of its own for each writing, so that two at the same moment do not take each other's file
    static NUMBER: AtomicU32 = AtomicU32::new(0);
    let mut part = path.as_os_str().to_owned();
    part.push(format!(".{}-{}.part", std::process::id(), NUMBER.fetch_add(1, Ordering::Relaxed)));
    let part = PathBuf::from(part);
    let run = || -> io::Result<bool> {
        let mut f = fs::File::create(&part)?;
        f.write_all(bytes)?;
        // on the disk before it takes the old file's place, in case the power goes
        f.sync_all()?;
        drop(f);
        if fs::read(&part)? != bytes { return Ok(false); }
        fs::rename(&part, path)?;
        Ok(true)
    };
    let res = run();
    if !matches!(res, Ok(true)) { let _ = fs::remove_file(&part); }
    match res { Ok(true) => Ok(()), Ok(false) => Err("the file did not read back correctly".into()), Err(e) => Err(plain(&e)) }
}

/// Like `write_safely`, and makes the folder first.
pub fn write_settings(name: &str, text: &str) -> bool {
    settings_file(name).is_some_and(|f| f.parent().is_some_and(|d| fs::create_dir_all(d).is_ok()) && write_safely(&f, text.as_bytes()).is_ok())
}

/// Text in any form Notepad saves it: UTF-8, "Unicode" (UTF-16) or the older ANSI.
pub fn read_text(path: &Path) -> Result<String, String> { Ok(text_of(fs::read(path).map_err(|e| plain(&e))?)) }

fn text_of(b: Vec<u8>) -> String {
    let wide = |f: fn([u8; 2]) -> u16| String::from_utf16_lossy(&b[2..].as_chunks::<2>().0.iter().map(|c| f(*c)).collect::<Vec<_>>());
    match &b[..] {
        [0xFF, 0xFE, ..] => wide(u16::from_le_bytes),
        [0xFE, 0xFF, ..] => wide(u16::from_be_bytes),
        _ => String::from_utf8(b).unwrap_or_else(|e| e.into_bytes().iter().map(|&c| c as char).collect()),
    }
}

/// A file that need not be there: its contents, nothing when there is no such file, or why it cannot be read.
pub fn read_if_there(path: &Path) -> Result<Option<Vec<u8>>, String> {
    match fs::read(path) { Ok(b) => Ok(Some(b)), Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(None), Err(e) => Err(plain(&e)) }
}

/// The text of a file StatRacers wrote itself. Damaged letters are an error here, not something to guess.
pub fn own_text(b: Vec<u8>) -> Result<String, String> {
    if b.starts_with(&[0xFF, 0xFE]) || b.starts_with(&[0xFE, 0xFF]) { return Ok(text_of(b)); }
    String::from_utf8(b).map_err(|_| "it is damaged".into())
}

/// What went wrong, in words for someone who does not program.
pub fn plain(e: &io::Error) -> String {
    match e.kind() {
        io::ErrorKind::NotFound => "the file or folder is not there any more".into(),
        io::ErrorKind::PermissionDenied => "Windows does not allow writing there, or the file is open in another program".into(),
        io::ErrorKind::StorageFull => "the disk is full".into(),
        _ => match e.raw_os_error() { Some(32 | 33) => "the file is open in another program".into(), _ => e.to_string() },
    }
}

/// The other computer that a path leads to, or nothing for a drive of this PC. Looking for a file there tells that computer who is asking.
/// Windows knows many spellings, so everything that starts like one and is not plainly a drive counts as another computer.
pub fn other_computer(path: &Path) -> Option<String> {
    let s = path.to_string_lossy().replace('/', r"\").to_lowercase();
    let special = [r"\\?\", r"\\.\", r"\??\"].iter().find_map(|p| s.strip_prefix(p));
    let address = match special {
        None => s.strip_prefix(r"\\")?,
        Some(rest) => match rest.strip_prefix(r"unc\") {
            Some(address) => address,
            None if s.starts_with(r"\\?\") && rest.as_bytes().first().is_some_and(u8::is_ascii_alphabetic) && rest[1..].starts_with(r":\") && !rest.contains("..") => return None,
            None => return Some(rest.to_string()),
        },
    };
    Some(address.split('\\').next().unwrap_or_default().to_string())
}

/// Tells whether a file still has the contents it had before.
pub fn print(path: &Path) -> Option<u64> { fs::read(path).ok().map(|b| print_of(&b)) }

pub fn print_of(bytes: &[u8]) -> u64 {
    let mut h = std::hash::DefaultHasher::new();
    h.write(bytes);
    h.finish()
}

/// A picture named in a profile: where it was, or beside the profile when both were moved together.
pub fn find_picture(path: &str, profile: Option<&Path>) -> Option<PathBuf> {
    let p = Path::new(path);
    if p.is_absolute() && p.is_file() { return Some(p.to_path_buf()); }
    find_beside(p, profile)
}

/// Never looks anywhere else: joining a folder with a full path gives that full path, so then only the name is used.
pub fn find_beside(p: &Path, profile: Option<&Path>) -> Option<PathBuf> {
    let (folder, name) = (profile?.parent()?, p.file_name()?);
    let near = p.components().next().is_some_and(|c| matches!(c, Component::Normal(_) | Component::CurDir | Component::ParentDir));
    near.then(|| folder.join(p)).into_iter().chain([folder.join(name)]).find(|f| f.is_file())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn folder(name: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("statracers-{name}-{}", std::process::id()));
        fs::create_dir_all(&d).unwrap();
        d
    }

    #[test]
    fn a_failed_save_reports_it_and_keeps_the_old_file() {
        let dir = folder("save");
        let file = dir.join("ä ö.txt");
        write_safely(&file, b"one").unwrap();
        write_safely(&file, b"two").unwrap();
        assert_eq!(fs::read(&file).unwrap(), b"two");
        assert!(write_safely(&dir.join("missing").join("a.txt"), b"x").unwrap_err().contains("not there"));
        // a folder of that name cannot be replaced by a file
        fs::create_dir(dir.join("taken")).unwrap();
        assert!(write_safely(&dir.join("taken"), b"x").is_err());
        assert_eq!(fs::read_dir(&dir).unwrap().count(), 2);
        fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn every_kind_of_notepad_file_opens() {
        let dir = folder("text");
        let f = dir.join("a.txt");
        for (bytes, want) in [("Zoë".as_bytes().to_vec(), "Zoë"), (vec![0xFF, 0xFE, b'Z', 0, b'o', 0, 0xEB, 0], "Zoë"), (vec![b'Z', b'o', 0xEB], "Zoë"), (vec![], "")] {
            fs::write(&f, bytes).unwrap();
            assert_eq!(read_text(&f).unwrap(), want);
        }
        fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn other_computers_are_recognised() {
        for p in [r"\\Nas\pictures\me.png", "//nas/pictures/me.png", r"\\?\UNC\nas\pictures\me.png", r"\\.\UNC\nas\pictures\me.png", r"\??\UNC\nas\pictures\me.png"] { assert_eq!(other_computer(Path::new(p)).as_deref(), Some("nas"), "{p}"); }
        for p in [r"\\.\C:\..\UNC\nas\me.png", r"\\?\GLOBALROOT\Device\Mup\nas\me.png", r"\\", r"\\?\", r"\??\C:\me.png"] { assert!(other_computer(Path::new(p)).is_some(), "{p}"); }
        for p in [r"C:\me.png", r"\\?\C:\me.png", r"\me.png", "me.png", r"..\me.png", ""] { assert_eq!(other_computer(Path::new(p)), None, "{p}"); }
    }

    #[test]
    fn beside_means_beside() {
        let d = folder("beside");
        fs::write(d.join("me.png"), "x").unwrap();
        let elsewhere = std::env::current_exe().unwrap();
        assert_eq!(find_beside(&elsewhere, Some(&d.join("p.txt"))), None);
        for p in [r"C:\old\me.png", r"\\nas\old\me.png", r"old\me.png", "me.png"] { assert_eq!(find_beside(Path::new(p), Some(&d.join("p.txt"))), Some(d.join("me.png")), "{p}"); }
        fs::remove_dir_all(d).unwrap();
    }

    #[test]
    fn pictures_that_moved_with_the_profile_are_found() {
        let dir = folder("pictures");
        fs::write(dir.join("me.png"), b"x").unwrap();
        let profile = dir.join("p.txt");
        assert_eq!(find_picture(&dir.join("me.png").to_string_lossy(), None), Some(dir.join("me.png")));
        assert_eq!(find_picture("Q:\\old place\\me.png", Some(&profile)), Some(dir.join("me.png")));
        assert_eq!(find_picture("me.png", Some(&profile)), Some(dir.join("me.png")));
        assert_eq!(find_picture("Q:\\old place\\you.png", Some(&profile)), None);
        assert_eq!(find_picture("", Some(&profile)), None);
        fs::remove_dir_all(&dir).unwrap();
    }
}
