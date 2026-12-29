//! Finds the StatRacers.exe that was built just before, so the updater can carry it, and adds icon and name.
use std::{env, path::PathBuf};

fn main() {
    // a neighbour of this build's own folder; works wherever the target folder is
    let out = PathBuf::from(env::var("OUT_DIR").unwrap());
    let program = out.ancestors().map(|d| d.join("StatRacers.exe")).find(|p| p.is_file()).expect("build StatRacers first: cargo build --release");
    // always: cargo compares times only, and would keep a wrong program that happens to be newer than the right one
    println!("cargo:rerun-if-changed=this file does not exist");
    println!("cargo:rustc-env=NEW_PROGRAM={}", program.display());
    if env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("windows") { return; }
    winresource::WindowsResource::new()
        .set_icon("../assets/brand/StatRacers.ico")
        .set("ProductName", "StatRacers Updater")
        .set("FileDescription", "StatRacers Updater")
        .set("OriginalFilename", "StatRacers-Updater.exe")
        .set("LegalCopyright", "Created and Developed by Lily Yoshimi & Ekouh")
        .set_manifest_file("../assets/brand/StatRacers.manifest")
        .compile()
        .expect("adding the Windows icon and version");
}
