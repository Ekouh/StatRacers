//! Where games keep their files on this PC. Only named folders are looked at; the disk is never searched.
use std::path::{Path, PathBuf};

/// The person's Documents folder, also when it was moved or belongs to OneDrive.
#[cfg(windows)]
pub fn documents() -> Option<PathBuf> {
    use windows_sys::Win32::{System::Com::CoTaskMemFree, UI::Shell::{FOLDERID_Documents, SHGetKnownFolderPath}};
    use std::os::windows::ffi::OsStringExt;
    let mut p = std::ptr::null_mut();
    // SAFETY: on success `p` is a text that ends with 0 and belongs to us until it is freed
    unsafe {
        let fine = SHGetKnownFolderPath(&FOLDERID_Documents, 0, std::ptr::null_mut(), &mut p) == 0 && !p.is_null();
        let path = fine.then(|| { let n = (0..).take_while(|i| *p.add(*i) != 0).count(); PathBuf::from(std::ffi::OsString::from_wide(std::slice::from_raw_parts(p, n))) });
        CoTaskMemFree(p.cast());
        path
    }
}
#[cfg(not(windows))]
pub fn documents() -> Option<PathBuf> { None }

/// Where Steam is installed, as Steam itself noted it.
#[cfg(windows)]
pub fn steam() -> Option<PathBuf> {
    use windows_sys::Win32::System::Registry::{RegGetValueW, HKEY_CURRENT_USER, RRF_RT_REG_SZ};
    let wide = |s: &str| s.encode_utf16().chain([0]).collect::<Vec<u16>>();
    let mut text = [0_u16; 1024];
    let mut size = std::mem::size_of_val(&text) as u32;
    // SAFETY: Windows writes at most `size` bytes and always ends the text
    let fine = unsafe { RegGetValueW(HKEY_CURRENT_USER, wide(r"Software\Valve\Steam").as_ptr(), wide("SteamPath").as_ptr(), RRF_RT_REG_SZ, std::ptr::null_mut(), text.as_mut_ptr().cast(), &mut size) == 0 };
    let noted = fine.then(|| PathBuf::from(String::from_utf16_lossy(&text[..text.iter().position(|c| *c == 0).unwrap_or(0)]).replace('/', "\\")));
    let usual = std::env::var_os("ProgramFiles(x86)").map(|p| Path::new(&p).join("Steam"));
    [noted, usual].into_iter().flatten().find(|p| p.join("steamapps").is_dir() || p.join("userdata").is_dir())
}
#[cfg(not(windows))]
pub fn steam() -> Option<PathBuf> { None }

/// Who is signed in to Steam on this PC, the one seen last first: the number and the name others see. The name someone signs in
/// with stands there too and is not looked at.
pub fn steam_users(steam: &Path) -> Vec<(String, String)> {
    let list = super::read_text(&steam.join("config").join("loginusers.vdf")).unwrap_or_default();
    let mut found: Vec<(String, String, u64)> = Vec::new();
    for (path, value) in vdf(&list) {
        let [top, id, what] = path.as_slice() else { continue };
        if top != "users" || id.len() != 17 || !id.bytes().all(|b| b.is_ascii_digit()) { continue; }
        let at = found.iter().position(|u| u.0 == *id).unwrap_or_else(|| { found.push((id.clone(), String::new(), 0)); found.len() - 1 });
        match what.as_str() { "personaname" => found[at].1 = value.chars().filter(|c| !c.is_control()).take(40).collect(), "timestamp" => found[at].2 = value.parse().unwrap_or(0), _ => {} }
    }
    found.sort_by_key(|u| std::cmp::Reverse(u.2));
    found.into_iter().map(|(id, name, _)| (id, name)).collect()
}

/// The folder of a game that was installed through Steam, on any drive.
pub fn steam_game(steam: &Path, id: u32) -> Option<PathBuf> {
    let list = super::read_text(&steam.join("steamapps").join("libraryfolders.vdf")).unwrap_or_default();
    let mut libraries = vec![steam.to_path_buf()];
    for (path, value) in vdf(&list) { if path.last().is_some_and(|k| k == "path") { libraries.push(value.into()); } }
    libraries.iter().filter(|l| super::other_computer(l).is_none()).find_map(|l| {
        let about = super::read_text(&l.join("steamapps").join(format!("appmanifest_{id}.acf"))).ok()?;
        let name = vdf(&about).into_iter().find(|(p, _)| p.len() == 2 && p[1] == "installdir")?.1;
        // a name, never a path that leads somewhere else
        let folder = l.join("steamapps").join("common").join(Path::new(&name).file_name()?);
        folder.is_dir().then_some(folder)
    })
}

/// Valve's text form: `"name" "value"` and `"name" { … }`. Gives every value with the names that lead to it, in lower case.
pub fn vdf(text: &str) -> Vec<(Vec<String>, String)> {
    let (mut out, mut path, mut key) = (Vec::new(), Vec::new(), None::<String>);
    let mut chars = text.chars().peekable();
    while let Some(c) = chars.next() {
        match c {
            '"' => {
                let mut s = String::new();
                while let Some(c) = chars.next() { match c { '"' => break, '\\' => s.extend(chars.next().map(|c| match c { 'n' => '\n', 't' => '\t', c => c })), c => s.push(c) } }
                match key.take() { None => key = Some(s.to_lowercase()), Some(k) => { let mut p: Vec<String> = path.clone(); p.push(k); out.push((p, s)); } }
            }
            '{' => path.push(key.take().unwrap_or_default()),
            '}' => { path.pop(); key = None; }
            '/' if chars.peek() == Some(&'/') => { chars.by_ref().find(|c| *c == '\n'); }
            _ => {}
        }
        if path.len() > 60 { break; }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn valves_files_are_understood() {
        let v = vdf("\"UserLocalConfigStore\"\n{\n\t\"friends\" { \"PersonaName\" \"A \\\"B\\\"\" }\n// note \"x\"\n\t\"apps\"\n\t{\n\t\t\"244210\"\n\t\t{\n\t\t\t\"Playtime\"\t\t\"612\"\n\t\t}\n\t}\n}");
        assert_eq!(v, [(vec!["userlocalconfigstore".into(), "friends".into(), "personaname".into()], "A \"B\"".to_string()), (vec!["userlocalconfigstore".into(), "apps".into(), "244210".into(), "playtime".into()], "612".into())]);
        assert!(vdf("}}{{\"").is_empty());
    }

    #[test]
    fn the_accounts_of_this_pc_are_known_by_number() {
        let d = std::env::temp_dir().join(format!("statracers-steam-users-{}", std::process::id()));
        std::fs::create_dir_all(d.join("config")).unwrap();
        assert!(steam_users(&d).is_empty());
        std::fs::write(d.join("config/loginusers.vdf"), "\"users\"\n{\n\t\"76561197960265738\"\n\t{\n\t\t\"AccountName\"\t\t\"secret_login\"\n\t\t\"PersonaName\"\t\t\"Zoë\"\n\t\t\"timestamp\"\t\t\"100\"\n\t}\n\t\"76561197960265999\"\n\t{\n\t\t\"PersonaName\"\t\t\"Max\"\n\t\t\"Timestamp\"\t\t\"200\"\n\t}\n\t\"7\" { \"PersonaName\" \"x\" }\n}").unwrap();
        let users = steam_users(&d);
        assert_eq!(users, [("76561197960265999".to_string(), "Max".to_string()), ("76561197960265738".into(), "Zoë".into())]);
        std::fs::remove_dir_all(d).unwrap();
    }

    #[test]
    fn a_game_is_found_on_another_drive() {
        let d = std::env::temp_dir().join(format!("statracers-steam-{}", std::process::id()));
        let other = d.join("library");
        std::fs::create_dir_all(d.join("steamapps")).unwrap();
        std::fs::create_dir_all(other.join("steamapps/common/Le Mans Ultimate")).unwrap();
        std::fs::write(d.join("steamapps/libraryfolders.vdf"), format!("\"libraryfolders\" {{ \"0\" {{ \"path\" \"{}\" }} }}", other.display().to_string().replace('\\', "\\\\"))).unwrap();
        std::fs::write(other.join("steamapps/appmanifest_2399420.acf"), "\"AppState\" { \"appid\" \"2399420\" \"installdir\" \"Le Mans Ultimate\" }").unwrap();
        assert_eq!(steam_game(&d, 2399420), Some(other.join("steamapps/common/Le Mans Ultimate")));
        assert_eq!(steam_game(&d, 1), None);
        std::fs::remove_dir_all(&d).unwrap();
    }
}
