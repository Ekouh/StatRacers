//! Version numbers, so that 2.2.10 counts as newer than 2.2.5.

/// Up to four numbers; what is missing is 0.
pub type Version = [u32; 4];

/// This program.
pub const TEXT: &str = env!("CARGO_PKG_VERSION");
pub fn this() -> Version { read(TEXT).map_or([0; 4], |(v, _)| v) }

/// The words that say a version is not finished yet.
const UNFINISHED: [&str; 8] = ["alpha", "beta", "rc", "pre", "preview", "dev", "nightly", "test"];

/// The first version a text names, such as "v2.2.10", "StatRacers 2.3" or "3", and whether it is an unfinished one ("2.3-beta").
/// People write names for people: a date or the 11 of "Windows 11" must not pass for a version.
pub fn read(text: &str) -> Option<(Version, bool)> {
    let whole = text.trim();
    let mut words = whole.split(|c: char| c.is_whitespace() || "-+_/:;,()[]".contains(c)).filter(|w| !w.is_empty());
    let found = words.by_ref().find_map(|word| {
        let marked = word.strip_prefix(['v', 'V']).map(|w| w.trim_start_matches('.'));
        let number = marked.unwrap_or(word).trim_end_matches('.');
        let parts: Vec<&str> = number.split('.').collect();
        // a single number is only one when nothing else stands there, or a "v" before it
        if parts.len() > 4 || (parts.len() == 1 && marked.is_none() && word != whole) { return None; }
        let mut v = [0; 4];
        for (to, p) in v.iter_mut().zip(&parts) {
            if p.is_empty() || p.len() > 3 || !p.bytes().all(|b| b.is_ascii_digit()) { return None; }
            *to = p.parse().ok()?;
        }
        Some(v)
    })?;
    let after = words.next().unwrap_or_default().to_lowercase();
    let after = after.split('.').next().unwrap_or_default().trim_end_matches(|c: char| c.is_ascii_digit());
    Some((found, UNFINISHED.contains(&after)))
}

/// As it is written for people: 2.3.0, and a fourth number only when there is one.
pub fn write(v: Version) -> String { if v[3] == 0 { format!("{}.{}.{}", v[0], v[1], v[2]) } else { format!("{}.{}.{}.{}", v[0], v[1], v[2], v[3]) } }

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn versions_are_compared_as_numbers() {
        let v = |t: &str| read(t).unwrap_or_else(|| panic!("{t}")).0;
        assert!(v("2.2.10") > v("2.2.5") && v("v2.3") > v("2.2.99") && v("3") > v("2.9.9") && v("2.2.5.1") > v("v.2.2.5") && v("2.2") < v("2.2.1"));
        assert_eq!((v("2"), v("V2.0"), v(" 2.0.0 ")), ([2, 0, 0, 0], [2, 0, 0, 0], [2, 0, 0, 0]));
        assert_eq!((write(v("v2.3")), write(v("1.0.2.4"))), ("2.3.0".into(), "1.0.2.4".into()));
        assert_eq!(write(this()), TEXT);
    }

    #[test]
    fn names_people_write_are_read_and_other_numbers_are_not() {
        for (text, want) in [("StatRacers 2.2.6", "2.2.6"), ("StatRacers-2.2.6.", "2.2.6"), ("Release 2026-12-30: 2.2.6 for Windows 11", "2.2.6"), ("30.12.2026 v2.2.6", "2.2.6"), ("(2.2.6)", "2.2.6"), ("v3 is here", "3.0.0")] { assert_eq!(read(text).map(|(v, _)| write(v)).as_deref(), Some(want), "{text}"); }
        for text in ["", "v", "latest", "for Windows 11", "2026-12-30", "30.12.2026", "1.2.3.4.5", "2..3", "2.x", "2.-1", "99999999999999.1", "release2.3", "٢.٣", "…"] { assert_eq!(read(text), None, "{text}"); }
    }

    #[test]
    fn unfinished_versions_are_noticed() {
        for t in ["2.3.0-beta", "v2.3-rc.1", "2.3.0 beta 2", "2.3.0-Alpha3"] { assert!(read(t).unwrap().1, "{t}"); }
        for t in ["2.3.0", "2.3.0 with a card preview", "2.3.0-hotfix"] { assert!(!read(t).unwrap().1, "{t}"); }
    }
}
