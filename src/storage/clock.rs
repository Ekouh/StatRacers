//! Days as text, without a calendar library.
use std::time::{SystemTime, UNIX_EPOCH};

/// Year, month and day of a number of days since 1 January 1970 (Howard Hinnant's method).
fn civil(days: i64) -> (i64, i64, i64) {
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let month = if mp < 10 { mp + 3 } else { mp - 9 };
    (yoe + era * 400 + i64::from(month <= 2), month, doy - (153 * mp + 2) / 5 + 1)
}

/// 2026-12-29 for seconds since 1970, in the time zone of this PC.
pub fn day_of(seconds: i64) -> String {
    // a damaged file can name any number
    let seconds = seconds.clamp(0, 253_402_214_400);
    let (y, m, d) = civil((seconds + offset(seconds)).div_euclid(86_400));
    format!("{y:04}-{m:02}-{d:02}")
}

/// 2026-12-30 00:11, in the time zone of this PC.
pub fn moment_of(seconds: i64) -> String {
    let s = seconds.clamp(0, 253_402_214_400);
    let there = (s + offset(s)).rem_euclid(86_400);
    format!("{} {:02}:{:02}", day_of(seconds), there / 3600, there % 3600 / 60)
}

/// The other way round.
fn days(y: i64, m: i64, d: i64) -> i64 {
    let y = if m <= 2 { y - 1 } else { y };
    let yoe = y.rem_euclid(400);
    let doy = (153 * (if m > 2 { m - 3 } else { m + 9 }) + 2) / 5 + d - 1;
    y.div_euclid(400) * 146_097 + yoe * 365 + yoe / 4 - yoe / 100 + doy - 719_468
}

/// Seconds since 1970 for a time written as 2021-01-08T19:00:12Z or 2019.09.10 5:40 PM GMT.
pub fn read(text: &str) -> Option<i64> {
    let n: Vec<i64> = text.split(|c: char| !c.is_ascii_digit()).filter(|p| !p.is_empty()).map_while(|p| p.parse().ok()).collect();
    let (y, m, d) = (*n.first()?, *n.get(1)?, *n.get(2)?);
    if !(1970..2200).contains(&y) || !(1..=12).contains(&m) || !(1..=31).contains(&d) { return None; }
    let (mut hour, minute) = (n.get(3).copied().unwrap_or(0), n.get(4).copied().unwrap_or(0));
    let second = if text.matches(':').count() >= 2 { n.get(5).copied().unwrap_or(0) } else { 0 };
    let up = text.to_ascii_uppercase();
    if up.contains("PM") && hour < 12 { hour += 12; } else if up.contains("AM") && hour == 12 { hour = 0; }
    (hour < 24 && minute < 60 && second < 61).then(|| days(y, m, d) * 86_400 + hour * 3600 + minute * 60 + second)
}

pub fn day(t: SystemTime) -> String { day_of(t.duration_since(UNIX_EPOCH).map_or(0, |d| d.as_secs() as i64)) }

/// How far this PC's clock is ahead of UTC at that moment.
#[cfg(windows)]
fn offset(seconds: i64) -> i64 {
    use windows_sys::Win32::{Foundation::{FILETIME, SYSTEMTIME}, System::Time::{FileTimeToSystemTime, SystemTimeToFileTime, SystemTimeToTzSpecificLocalTime}};
    let ticks = |f: FILETIME| (i64::from(f.dwHighDateTime) << 32) | i64::from(f.dwLowDateTime);
    let start = (seconds + 11_644_473_600) * 10_000_000;
    let from = FILETIME { dwLowDateTime: start as u32, dwHighDateTime: (start >> 32) as u32 };
    let (mut utc, mut local, mut to) = (SYSTEMTIME::default(), SYSTEMTIME::default(), FILETIME::default());
    // SAFETY: all pointers lead to values on this stack; no time zone means the PC's own
    let fine = unsafe { FileTimeToSystemTime(&from, &mut utc) != 0 && SystemTimeToTzSpecificLocalTime(std::ptr::null(), &utc, &mut local) != 0 && SystemTimeToFileTime(&local, &mut to) != 0 };
    if fine { (ticks(to) - start) / 10_000_000 } else { 0 }
}
#[cfg(not(windows))]
fn offset(_: i64) -> i64 { 0 }

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn days_are_counted_correctly() {
        for (days, want) in [(0, (1970, 1, 1)), (59, (1970, 3, 1)), (11_016, (2000, 2, 29)), (20_816, (2026, 12, 29)), (-1, (1969, 12, 31))] { assert_eq!(civil(days), want); }
        for d in [-800_000, -1, 0, 59, 11_016, 20_816, 200_000] { let (y, m, x) = civil(d); assert_eq!(days(y, m, x), d); }
        for (text, want) in [("2021-01-08T19:00:12Z", Some(1_610_132_412)), ("2019.09.10 5:40 PM GMT", Some(1_568_137_200)), ("2021-01-08", Some(1_610_064_000)), ("soon", None), ("2021-13-08", None)] { assert_eq!(read(text), want, "{text}"); }
        assert!(offset(1_700_000_000).abs() <= 14 * 3600);
    }
}
