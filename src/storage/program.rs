//! `program.json`: what StatRacers remembers about itself, apart from the look, the window and the connections. Which guide was
//! seen, whether it may look for new versions, and what it found. Read anew each time, so that two open windows of
//! StatRacers do not undo each other's entries.
use super::{read_settings, settings, settings_file, write_settings};
use crate::version::{self, Version};
use serde_json::{Map, Value};
use std::sync::Mutex;

const FILE: &str = "program.json";
const DAY: u64 = 24 * 60 * 60;

/// Everything in the file, also what only a newer version understands. An entry that makes no sense counts as missing.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Program(Map<String, Value>);

impl Program {
    fn from_text(t: &str) -> Option<Self> { serde_json::from_str(t.trim_start_matches('\u{feff}')).ok().map(Self) }

    /// A missing or damaged file is like an empty one.
    pub fn load() -> Self { read_settings(FILE, false, Self::from_text).unwrap_or_default() }

    /// Writes these entries and leaves all others as they are.
    pub fn change(entries: &[(&str, Value)]) -> bool {
        static ONE: Mutex<()> = Mutex::new(());
        let _one = ONE.lock().unwrap_or_else(|e| e.into_inner());
        let mut now = Self::load();
        for (name, v) in entries { now.0.insert((*name).into(), v.clone()); }
        serde_json::to_string_pretty(&now.0).is_ok_and(|t| write_settings(FILE, &t))
    }

    /// To be called when the program starts: notes once whether this is the first StatRacers on this PC.
    pub fn begin() -> Self {
        if Self::load().0.contains_key("since") { return Self::load(); }
        Self::change(&[("since", if used_before() { "" } else { version::TEXT }.into())]);
        Self::load()
    }

    pub fn text(&self, name: &str) -> &str { self.0.get(name).and_then(Value::as_str).unwrap_or_default() }

    /// Which guide to show: "welcome" to someone new, "news" after an update, or "" when this version's was seen.
    pub fn guide(&self) -> &'static str {
        if version::read(self.text("tutorial")).is_some_and(|(seen, _)| seen >= version::this()) { "" } else if self.text("since") == version::TEXT { "welcome" } else { "news" }
    }

    /// Whether linking an account was offered once, before the first game.
    pub fn offered(&self) -> bool { self.0.get("offered").and_then(Value::as_bool).unwrap_or(false) }

    /// Whether StatRacers may look for a new version by itself.
    pub fn updates(&self) -> bool { self.0.get("updates").and_then(Value::as_bool).unwrap_or(true) }

    /// Whether the last look was long enough ago. A clock that was put back must not stop it for years.
    pub fn due(&self, now: u64) -> bool { let last = self.0.get("checked").and_then(Value::as_u64).unwrap_or(0); now < last || now - last >= DAY }

    /// The newer version that was found, and the name of its page. Nothing once it is the one that is running.
    pub fn found(&self) -> Option<(Version, String, String)> {
        let f = self.0.get("found")?;
        let text = |name: &str| f.get(name).and_then(Value::as_str).unwrap_or_default().to_string();
        let (v, _) = version::read(&text("version"))?;
        (v > version::this()).then(|| (v, text("tag"), text("date")))
    }
}

/// Whether an earlier version has left settings here.
fn used_before() -> bool {
    let files = |d: std::path::PathBuf| std::fs::read_dir(d).is_ok_and(|mut l| l.any(|f| f.is_ok_and(|f| f.file_name() != FILE)));
    settings_file("").is_some_and(files) || settings("Driver Card Creator", "").is_some_and(files)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn of(v: Value) -> Program { Program::from_text(&v.to_string()).unwrap() }

    #[test]
    fn missing_and_senseless_entries_mean_the_usual() {
        for p in [Program::default(), of(json!({ "tutorial": 5, "updates": "maybe", "checked": -3, "found": [1], "told": null })), of(json!({ "tutorial": "soon", "found": { "version": 3 } }))] {
            assert_eq!((p.guide(), p.updates(), p.due(1_800_000_000), p.found(), p.text("told")), ("news", true, true, None, ""), "{p:?}");
        }
        for t in ["", "{", "[]", "null", "\"x\"", "{\"updates\":fal"] { assert_eq!(Program::from_text(t), None, "{t}"); }
        assert!(!Program::from_text("\u{feff}{\"updates\":false}").unwrap().updates());
    }

    #[test]
    fn each_guide_is_shown_once() {
        let now = version::TEXT;
        assert_eq!(of(json!({ "since": now })).guide(), "welcome");
        assert_eq!(of(json!({ "since": now, "tutorial": now })).guide(), "");
        assert_eq!(of(json!({ "since": "", "tutorial": "2.0.1" })).guide(), "news");
        assert_eq!(of(json!({ "since": "2.0.1", "tutorial": "999.1" })).guide(), "", "going back to an older version is not news");
    }

    #[test]
    fn at_most_one_look_a_day() {
        let p = of(json!({ "checked": 1_000_000 }));
        assert_eq!((p.due(1_000_000), p.due(1_000_000 + DAY - 1), p.due(1_000_000 + DAY), p.due(999_999)), (false, false, true, true));
    }

    #[test]
    fn a_found_version_is_forgotten_once_it_runs() {
        let found = |v: &str| of(json!({ "found": { "version": v, "tag": "t", "date": "2027-01-10" } })).found().map(|f| version::write(f.0));
        assert_eq!((found("999.0.1").as_deref(), found(version::TEXT), found("1.0")), (Some("999.0.1"), None, None));
    }
}
