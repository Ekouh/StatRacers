//! Two jobs: list every file of `ui/` and `assets/` so the program carries them inside itself,
//! and give the Windows program its icons, name and version. A new file in `assets/games/` is a new game.
use std::{env, fs, path::Path};

/// Asset folders and files the interface asks for while it runs.
const SERVED: [&str; 8] = ["ui", "assets/licences", "assets/backgrounds", "assets/flags", "assets/fonts", "assets/icons", "assets/placeholders", "assets/brand"];

fn collect(dir: &Path, out: &mut Vec<String>) {
    let mut entries: Vec<_> = fs::read_dir(dir).unwrap_or_else(|e| panic!("{}: {e}", dir.display())).map(|e| e.unwrap().path()).collect();
    entries.sort();
    for path in entries {
        if path.is_dir() { collect(&path, out) } else { out.push(path.to_string_lossy().replace('\\', "/")) }
    }
}

fn main() {
    let mut files = vec![];
    for dir in SERVED {
        println!("cargo:rerun-if-changed={dir}");
        collect(Path::new(dir), &mut files);
    }
    let root = env::var("CARGO_MANIFEST_DIR").unwrap().replace('\\', "/");
    let rows: String = files.iter().map(|f| format!("    (\"{}\", include_bytes!(\"{root}/{f}\")),\n", f.strip_prefix("ui/").unwrap_or(f))).collect();
    let code = format!("/// Path as the interface asks for it, and the contents.\npub static FILES: &[(&str, &[u8])] = &[\n{rows}];\n");
    println!("cargo:rerun-if-changed=assets/games");
    let mut games = vec![];
    collect(Path::new("assets/games"), &mut games);
    let rows: String = games.iter().map(|f| format!("    (\"{}\", include_str!(\"{root}/{f}\")),\n", f.trim_start_matches("assets/games/").trim_end_matches(".json"))).collect();
    let code = format!("{code}\n/// The id of each game and its file.\npub static GAMES: &[(&str, &str)] = &[\n{rows}];\n");
    fs::write(Path::new(&env::var("OUT_DIR").unwrap()).join("embedded.rs"), code).unwrap();

    if env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("windows") { return; }
    let mut r = winresource::WindowsResource::new();
    // 1 is the icon on its dark tile (taskbar, Explorer), 2 the see-through one (title bar)
    r.set_icon_with_id("assets/brand/StatRacers.ico", "1")
        .set_icon_with_id("assets/brand/StatRacers_transparent.ico", "2")
        .set("ProductName", "StatRacers")
        .set("FileDescription", "StatRacers")
        .set("OriginalFilename", "StatRacers.exe")
        .set("LegalCopyright", "Created by Ekouh & Lily Yoshimi")
        .set_manifest_file("assets/brand/StatRacers.manifest");
    r.compile().expect("adding the Windows icons and version");
}
