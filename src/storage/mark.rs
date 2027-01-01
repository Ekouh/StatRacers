//! What tells one picture or file from another: its contents, never its name, and when it was made.
use super::clock;
use std::{path::Path, time::{SystemTime, UNIX_EPOCH}};

/// The same for the same contents on every PC and in every version, so it may stand in files (FNV-1a, with the length).
pub fn fingerprint(bytes: &[u8]) -> String {
    let h = bytes.iter().fold(0xcbf2_9ce4_8422_2325_u64, |h, b| (h ^ u64::from(*b)).wrapping_mul(0x0100_0000_01b3));
    format!("{h:016x}{:x}", bytes.len())
}

/// When a picture was taken or a file written, as 2026-12-30 00:11. Its name says it best, because copying and sending a file
/// changes the time Windows shows. Nothing when both are in the future.
pub fn taken(path: &Path) -> String {
    let seconds = |t: SystemTime| t.duration_since(UNIX_EPOCH).map_or(0, |d| d.as_secs() as i64);
    let now = clock::moment_of(seconds(SystemTime::now()));
    let named = path.file_stem().and_then(|n| in_name(&n.to_string_lossy()));
    let written = || std::fs::metadata(path).and_then(|m| m.modified()).map(|t| clock::moment_of(seconds(t))).ok();
    named.filter(|t| *t <= now).or_else(written).filter(|t| *t <= now).unwrap_or_default()
}

/// A day and time in a file name, year first: "Screenshot 2026-12-30 001140", "2026.12.30 - 00.11.40.96", "20261230001140_1".
/// Names with the year last, as the Xbox Game Bar writes them, do not say which number is the month.
fn in_name(name: &str) -> Option<String> {
    let runs: Vec<&str> = name.split(|c: char| !c.is_ascii_digit()).filter(|r| !r.is_empty()).collect();
    let fine = |y: &str, m: &str, d: &str, h: &str, min: &str| {
        let n = |s: &str| s.parse::<u32>().unwrap_or(99);
        (y.len() == 4 && (2000..2100).contains(&n(y)) && (1..=12).contains(&n(m)) && (1..=31).contains(&n(d)) && n(h) < 24 && n(min) < 60).then(|| format!("{y}-{:02}-{:02} {:02}:{:02}", n(m), n(d), n(h), n(min)))
    };
    let clock = |rest: &[&str]| -> Option<(String, String)> { match rest { [t, ..] if t.len() == 6 || t.len() == 4 => Some((t[..2].into(), t[2..4].into())), [h, m, _, ..] if h.len() <= 2 && m.len() == 2 => Some(((*h).into(), (*m).into())), _ => None } };
    for (i, r) in runs.iter().enumerate() {
        if r.len() == 14 { if let Some(t) = fine(&r[..4], &r[4..6], &r[6..8], &r[8..10], &r[10..12]) { return Some(t); } }
        let (day, rest) = if r.len() == 8 { ((&r[..4], &r[4..6], &r[6..]), &runs[i + 1..]) } else if r.len() == 4 && runs.len() > i + 2 && runs[i + 1].len() == 2 && runs[i + 2].len() == 2 { ((*r, runs[i + 1], runs[i + 2]), &runs[i + 3..]) } else { continue };
        let (h, m) = clock(rest).unwrap_or(("0".into(), "0".into()));
        if let Some(t) = fine(day.0, day.1, day.2, &h, &m) { return Some(t); }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn contents_and_not_names_make_the_mark() {
        assert_eq!(fingerprint(b""), "cbf29ce4842223250");
        assert_eq!(fingerprint(b"a"), "af63dc4c8601ec8c1");
        assert_ne!(fingerprint(b"ab"), fingerprint(b"ba"));
    }

    #[test]
    fn times_in_the_names_of_pictures() {
        for (name, want) in [("Screenshot 2026-12-30 001140", Some("2026-12-30 00:11")), ("Desktop Screenshot 2026.12.30 - 00.11.40.96", Some("2026-12-30 00:11")), ("20261230001140_1", Some("2026-12-30 00:11")), ("NFS 20261230", Some("2026-12-30 00:00")), ("Forza Horizon 5 12_30_2026 1_11_40 AM", None), ("Gran Turismo 7", None), ("2026-13-40 001140", None), ("12345678901234", None), ("Forza Horizon 5_20261230001140", Some("2026-12-30 00:11"))] { assert_eq!(in_name(name).as_deref(), want, "{name}"); }
    }
}
