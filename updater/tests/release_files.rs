//! What must be true of the two finished files: the updater brings exactly the program beside it, and neither names the PC they were built on.
use std::{fs, path::Path};

/// Release files name no folder of the PC they were built on: its Windows account would be in there.
#[cfg(not(debug_assertions))]
#[test]
fn the_files_do_not_name_the_account() {
    let home = std::env::var("USERPROFILE").unwrap();
    let account = Path::new(&home).file_name().unwrap().to_str().unwrap();
    let updater = Path::new(env!("CARGO_BIN_EXE_StatRacers-Updater"));
    for file in [updater.to_path_buf(), updater.with_file_name("StatRacers.exe")] {
        let bytes = fs::read(&file).unwrap();
        for folder in [format!("Users\\{account}"), format!("Users/{account}")] {
            let wide: Vec<u8> = folder.encode_utf16().flat_map(u16::to_le_bytes).collect();
            for text in [folder.as_bytes(), &wide] {
                assert!(!bytes.windows(text.len()).any(|w| w == text), "{} contains {folder}", file.display());
            }
        }
    }
}

#[test]
fn the_updater_carries_the_program_beside_it() {
    let updater = Path::new(env!("CARGO_BIN_EXE_StatRacers-Updater"));
    let (program, updater) = (fs::read(updater.with_file_name("StatRacers.exe")).unwrap(), fs::read(updater).unwrap());
    let start = &program[..512];
    let same = (0..updater.len().saturating_sub(program.len())).any(|i| updater[i] == b'M' && updater[i..].starts_with(start) && updater[i..].starts_with(&program));
    assert!(same, "build again in this order: cargo build, then cargo build -p updater (never both with --workspace)");
}
