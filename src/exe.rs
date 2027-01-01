//! What a program file says about itself. StatRacers and its updater both use this, so that no other program is ever replaced.

pub fn wide(s: &str) -> Vec<u8> { s.encode_utf16().flat_map(u16::to_le_bytes).collect() }

pub fn mentions(file: &[u8], name: &str) -> bool {
    // file details are stored with two bytes for each letter
    [name.as_bytes(), &wide(name)].iter().any(|n| file.windows(n.len()).any(|w| w == *n))
}

/// Whether it is the updater and not the program. Only the file details say so, with two bytes for each letter. The name is put
/// together here, because updaters before 2.4.0 look for it anywhere in a file and would take StatRacers for one of them.
pub fn updater(file: &[u8]) -> bool {
    let name = wide(&["StatRacers", "Updater"].join(" "));
    file.windows(name.len()).any(|w| w == name)
}

/// The version in a program's file details, such as 2.0.0.
pub fn version(file: &[u8]) -> Option<String> {
    let name = wide("FileVersion\0");
    let at = file.windows(name.len()).rposition(|w| w == name)? + name.len();
    let letters = file[at..].as_chunks::<2>().0.iter().map(|c| u16::from_le_bytes(*c)).skip_while(|c| *c == 0).take(24).take_while(|c| *c != 0);
    let found = String::from_utf16_lossy(&letters.collect::<Vec<_>>());
    (!found.is_empty() && found.split('.').all(|n| n.parse::<u32>().is_ok())).then_some(found)
}
