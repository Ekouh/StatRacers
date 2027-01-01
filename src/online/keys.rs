//! Keys of online services, in Windows' own store for passwords (Credential Manager). They are encrypted for this Windows
//! account, and never stand in a settings file, a profile, a message or a log.
use crate::storage;

/// Names the settings folder too, so that a copy that is only tested never touches the keys of the real one.
fn target(service: &str) -> Vec<u16> {
    let place = storage::settings_file("").map(|p| storage::print_of(p.to_string_lossy().to_lowercase().as_bytes())).unwrap_or_default();
    format!("StatRacers/{service}/{:08x}", place as u32).encode_utf16().chain([0]).collect()
}

/// A key together with who may get it. A key is never sent to anyone else, whatever the settings file says.
pub struct Key { pub text: String, pub receiver: String }

/// Longest key that is accepted. Real ones have less than 200 signs.
const LONGEST: usize = 1000;

#[cfg(windows)]
pub fn save(service: &str, receiver: &str, key: &str) -> bool {
    use windows_sys::Win32::Security::Credentials::{CredWriteW, CREDENTIALW, CRED_PERSIST_LOCAL_MACHINE, CRED_TYPE_GENERIC};
    if key.is_empty() || key.len() > LONGEST { return false; }
    let (mut name, mut blob) = (target(service), key.as_bytes().to_vec());
    let mut user: Vec<u16> = receiver.chars().take(200).collect::<String>().encode_utf16().chain([0]).collect();
    let c = CREDENTIALW { Type: CRED_TYPE_GENERIC, TargetName: name.as_mut_ptr(), CredentialBlobSize: blob.len() as u32, CredentialBlob: blob.as_mut_ptr(), Persist: CRED_PERSIST_LOCAL_MACHINE, UserName: user.as_mut_ptr(), ..Default::default() };
    // SAFETY: every pointer leads to a buffer that lives until the call is over
    unsafe { CredWriteW(&c, 0) != 0 }
}

#[cfg(windows)]
pub fn load(service: &str) -> Option<Key> {
    use windows_sys::Win32::Security::Credentials::{CredFree, CredReadW, CREDENTIALW, CRED_TYPE_GENERIC};
    let mut c: *mut CREDENTIALW = std::ptr::null_mut();
    // SAFETY: on success `c` is a valid entry until it is freed
    unsafe {
        if CredReadW(target(service).as_ptr(), CRED_TYPE_GENERIC, 0, &mut c) == 0 || c.is_null() { return None; }
        let key = if (*c).CredentialBlob.is_null() { None } else { String::from_utf8(std::slice::from_raw_parts((*c).CredentialBlob, (*c).CredentialBlobSize as usize).to_vec()).ok() };
        let receiver = if (*c).UserName.is_null() { String::new() } else { let n = (0..600).take_while(|i| *(*c).UserName.add(*i) != 0).count(); String::from_utf16_lossy(std::slice::from_raw_parts((*c).UserName, n)) };
        CredFree(c.cast());
        key.filter(|k| !k.is_empty()).map(|text| Key { text, receiver })
    }
}

#[cfg(windows)]
pub fn forget(service: &str) {
    use windows_sys::Win32::Security::Credentials::{CredDeleteW, CRED_TYPE_GENERIC};
    // SAFETY: the name ends with 0; an entry that is not there is fine
    unsafe { CredDeleteW(target(service).as_ptr(), CRED_TYPE_GENERIC, 0); }
}

#[cfg(not(windows))]
pub fn save(_: &str, _: &str, _: &str) -> bool { false }
#[cfg(not(windows))]
pub fn load(_: &str) -> Option<Key> { None }
#[cfg(not(windows))]
pub fn forget(_: &str) {}

#[cfg(all(test, windows))]
mod tests {
    use super::*;

    #[test]
    fn keys_are_kept_by_windows_and_can_be_removed() {
        let name = format!("test-{}", std::process::id());
        assert!(load(&name).is_none());
        assert!(save(&name, "A", "secret-ü-1") && save(&name, "Brüder GmbH", "secret-ü-2"));
        assert!(load(&name).is_some_and(|k| (k.text.as_str(), k.receiver.as_str()) == ("secret-ü-2", "Brüder GmbH")));
        forget(&name);
        assert!(load(&name).is_none());
        assert!(!save(&name, "A", "") && !save(&name, "A", &"x".repeat(2000)));
        forget(&name);
    }
}
