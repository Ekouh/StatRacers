//! What a bug report may say about this PC: the version of Windows, nothing that tells one PC from another.

#[cfg(windows)]
pub fn windows() -> String {
    use windows_sys::Win32::System::Registry::{RegGetValueW, HKEY_LOCAL_MACHINE, RRF_RT_REG_DWORD, RRF_RT_REG_SZ};
    let wide = |s: &str| s.encode_utf16().chain([0]).collect::<Vec<u16>>();
    let key = wide(r"SOFTWARE\Microsoft\Windows NT\CurrentVersion");
    let text = |name: &str| {
        let (mut text, mut size) = ([0_u16; 64], 128_u32);
        // SAFETY: Windows writes at most `size` bytes, the size of `text`, and always ends the text
        let fine = unsafe { RegGetValueW(HKEY_LOCAL_MACHINE, key.as_ptr(), wide(name).as_ptr(), RRF_RT_REG_SZ, std::ptr::null_mut(), text.as_mut_ptr().cast(), &mut size) } == 0;
        if fine { String::from_utf16_lossy(&text).trim_end_matches('\0').to_string() } else { String::new() }
    };
    let (mut patch, mut size) = (0_u32, 4_u32);
    // SAFETY: the same, for a number of four bytes
    let patched = unsafe { RegGetValueW(HKEY_LOCAL_MACHINE, key.as_ptr(), wide("UBR").as_ptr(), RRF_RT_REG_DWORD, std::ptr::null_mut(), std::ptr::addr_of_mut!(patch).cast(), &mut size) } == 0;
    let build = text("CurrentBuildNumber");
    // Windows 11 still calls itself 10 there; only its build number tells
    let name = match build.parse::<u32>() { Ok(n) if n >= 22_000 => "Windows 11", Ok(_) => "Windows 10", Err(_) => return "Windows".into() };
    format!("{name} {}, build {build}{}", text("DisplayVersion"), if patched { format!(".{patch}") } else { String::new() }).replace(" ,", ",")
}
#[cfg(not(windows))]
pub fn windows() -> String { "not Windows".into() }

#[cfg(all(test, windows))]
mod tests {
    #[test]
    fn windows_is_named() { let w = super::windows(); assert!((w.starts_with("Windows 10") || w.starts_with("Windows 11")) && w.contains(", build "), "{w}"); }
}
