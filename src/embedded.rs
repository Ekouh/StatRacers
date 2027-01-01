//! The interface, fonts and pictures that travel inside the program. `build.rs` makes the list.
use std::borrow::Cow;

include!(concat!(env!("OUT_DIR"), "/embedded.rs"));

/// Contents and type of a file. While developing, `ui/` is read from disk, so a reload shows a change at once.
pub fn get(path: &str) -> Option<(Cow<'static, [u8]>, &'static str)> {
    let path = path.trim_start_matches('/');
    let path = if path.is_empty() { "index.html" } else { path };
    let built_in = FILES.iter().find(|f| f.0 == path)?.1;
    let body = if cfg!(debug_assertions) && !path.starts_with("assets/") {
        std::fs::read(concat!(env!("CARGO_MANIFEST_DIR"), "/ui/").to_owned() + path).map_or(Cow::Borrowed(built_in), Cow::Owned)
    } else { Cow::Borrowed(built_in) };
    let mime = match path.rsplit('.').next().unwrap_or("") {
        "html" => "text/html; charset=utf-8",
        "css" => "text/css; charset=utf-8",
        "js" => "text/javascript; charset=utf-8",
        "svg" => "image/svg+xml",
        "txt" => "text/plain; charset=utf-8",
        "png" => "image/png",
        "otf" => "font/otf",
        _ => "application/octet-stream",
    };
    Some((body, mime))
}

#[cfg(test)]
mod tests {
    #[test]
    fn the_program_carries_its_files() {
        for f in ["/", "/index.html", "assets/fonts/pro-racing_slant.otf", "assets/flags/jp.png", "assets/placeholders/helmet.png", "assets/licences/licences.txt"] { assert!(super::get(f).is_some_and(|b| !b.0.is_empty()), "{f}"); }
        assert!(super::get("/../Cargo.toml").is_none());
    }
}
