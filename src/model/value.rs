//! What a statistic can be worth: a count, a lap time, a grade and so on, and how each is read from text.
//! The same reading is used for what is typed, for screenshots and for files.
use serde::{Deserialize, Serialize, Serializer};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Kind {
    /// Whole numbers: wins, races, cars.
    Count,
    /// A rating or an average, which may have decimals.
    Number,
    Percent,
    Money,
    Distance,
    Speed,
    /// Time played or driven, in seconds.
    Duration,
    /// A lap or stage time, in seconds.
    Lap,
    Level,
    /// A finishing position.
    Place,
    /// One of a few words or letters, such as a licence class.
    Grade,
    #[default]
    Text,
}

#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(untagged)]
pub enum Value { Number(f64), Text(String) }

impl Serialize for Value {
    /// 1284, not 1284.0: people may look into the file.
    fn serialize<S: Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        match self {
            Self::Number(n) if n.fract() == 0.0 && n.abs() < 9e15 => s.serialize_i64(*n as i64),
            Self::Number(n) => s.serialize_f64(*n),
            Self::Text(t) => s.serialize_str(t),
        }
    }
}

impl Value {
    /// The same for a person: a rounded lap time or another way of writing a word is no difference.
    pub fn same(&self, other: &Value) -> bool {
        match (self, other) {
            (Self::Number(a), Self::Number(b)) => (a - b).abs() <= 0.0005_f64.max(a.abs() * 1e-9),
            (Self::Text(a), Self::Text(b)) => plain(a) == plain(b),
            _ => false,
        }
    }
    pub fn number(&self) -> Option<f64> { if let Self::Number(n) = self { Some(*n) } else { None } }
}

/// Lower case letters and digits only, for comparing.
pub fn plain(s: &str) -> String { s.chars().filter(|c| c.is_alphanumeric()).flat_map(char::to_lowercase).collect() }

#[derive(Clone, Debug, PartialEq)]
pub struct Parsed {
    pub value: Value,
    pub unit: String,
    /// False when a sign had to be guessed, for example a 0 written as the letter O.
    pub exact: bool,
}

const MONEY: [&str; 16] = ["cr.", "cr", "credits", "$", "€", "£", "¥", "₵", "₡", "₽", "₹", "usd", "eur", "sp", "bank", "rep"];
const SPEED: [(&str, &str); 6] = [("km/h", "km/h"), ("kmh", "km/h"), ("kph", "km/h"), ("kmlh", "km/h"), ("mph", "mph"), ("mp/h", "mph")];
const DISTANCE: [(&str, &str); 15] = [("kilometers", "km"), ("kilometres", "km"), ("kms", "km"), ("km", "km"), ("miles", "mi"), ("mi", "mi"), ("yards", "yd"), ("yds", "yd"), ("yd", "yd"), ("meters", "m"), ("metres", "m"), ("feet", "ft"), ("ft", "ft"), ("m", "m"), ("ml", "mi")];

/// What a unit measures, and how much of the standard unit (km, km/h) one of it is.
fn measure(unit: &str) -> Option<(Kind, f64)> {
    Some(match unit { "km" => (Kind::Distance, 1.0), "mi" => (Kind::Distance, 1.609_344), "m" => (Kind::Distance, 0.001), "yd" => (Kind::Distance, 0.000_914_4), "ft" => (Kind::Distance, 0.000_304_8), "km/h" => (Kind::Speed, 1.0), "mph" => (Kind::Speed, 1.609_344), _ => return None })
}

/// The same amount in another unit. Nothing if the two units do not measure the same; a missing unit is taken for the other one.
pub fn convert(v: f64, from: &str, to: &str) -> Option<f64> {
    if from == to || from.is_empty() || to.is_empty() { return Some(v); }
    let ((a, x), (b, y)) = (measure(from)?, measure(to)?);
    (a == b).then_some(v * x / y)
}

/// The largest number a statistic can have.
pub const MOST: f64 = 1e15;

/// 1057 as 1,057, and 12.5 as 12.5.
pub fn grouped(v: f64) -> String {
    let text = format!("{}", (v * 10.0).round() / 10.0);
    let (whole, rest) = text.split_once('.').map_or((text.as_str(), None), |(a, b)| (a, Some(b)));
    let (minus, digits) = whole.strip_prefix('-').map_or(("", whole), |d| ("-", d));
    let mut out = String::new();
    for (i, c) in digits.chars().enumerate() { if i > 0 && (digits.len() - i) % 3 == 0 { out.push(','); } out.push(c); }
    format!("{minus}{out}{}", rest.map(|r| format!(".{r}")).unwrap_or_default())
}

/// Reads a text as this kind of value. `words` are the only texts a grade can have, `unit` is used when the text names none.
pub fn parse(kind: Kind, text: &str, unit: &str, words: &[String]) -> Option<Parsed> {
    let t = text.trim().trim_matches(|c: char| "|:;•·…".contains(c)).trim();
    if t.is_empty() { return None; }
    // no statistic is larger than that, and what cannot be kept is refused at once
    let number = |value: f64, unit: &str, exact: bool| (value.abs() <= MOST).then(|| Parsed { value: Value::Number(value), unit: unit.into(), exact });
    match kind {
        Kind::Text => { let t: String = t.split_whitespace().collect::<Vec<_>>().join(" "); Some(Parsed { value: Value::Text(t), unit: unit.into(), exact: true }) }
        Kind::Grade => grade(t, words).map(|(w, exact)| Parsed { value: Value::Text(w), unit: String::new(), exact }),
        Kind::Lap => lap(t).and_then(|(s, exact)| number(s, "", exact)),
        Kind::Duration => duration(t).and_then(|(s, exact)| number(s, "", exact)),
        Kind::Percent => {
            // "%" is often read as "0/0", "o/o" or "96"
            let low = t.to_lowercase();
            let cut = ["%", "0/0", "o/o", "0/o", "o/0"].iter().find_map(|e| low.strip_suffix(e).map(|r| (r.trim().to_string(), *e == "%")));
            let (rest, exact) = cut.unwrap_or((low, true));
            let (n, clean) = decimal(&rest, false)?;
            if (0.0..=100.0).contains(&n) { number(n, "%", exact && clean) } else { None }
        }
        Kind::Money => {
            // -$1,250 and $-1,250
            let (minus, t) = match t.strip_prefix(['-', '−']) { Some(r) => (-1.0, r.trim_start()), None => (1.0, t) };
            let low = t.to_lowercase();
            let (rest, sign) = match MONEY.iter().find(|m| low.starts_with(**m) || low.ends_with(**m)) {
                Some(m) => {
                    let signs = m.chars().count();
                    if let Some(rest) = low.strip_prefix(*m) { (rest.to_string(), t.chars().take(signs).collect()) }
                    else { (low[..low.len() - m.len()].to_string(), t.chars().skip(t.chars().count().saturating_sub(signs)).collect()) }
                }
                // a sign the reader does not know comes out as some letter: "C 172 000" for ₵ 172 000
                None => match low.split_once(' ') { Some((sign, rest)) if sign.chars().count() == 1 && !sign.starts_with(|c: char| c.is_ascii_digit()) && rest.trim_start().starts_with(|c: char| c.is_ascii_digit()) => (rest.to_string(), unit.to_string()), _ => (low, unit.to_string()) },
            };
            let (n, exact) = many(&rest, true)?;
            number(minus * n, sign.trim(), exact)
        }
        Kind::Distance => {
            let low = t.to_lowercase();
            let (rest, unit) = DISTANCE.iter().find_map(|(end, u)| low.strip_suffix(end).filter(|r| r.trim_end().ends_with(|c: char| c.is_ascii_digit() || ".,okm".contains(c))).map(|r| (r.trim().to_string(), *u))).unwrap_or((low.clone(), unit));
            let (n, exact) = many(&rest, false).filter(|(n, _)| *n >= 0.0)?;
            // 812.345 km can be eight hundred or eight hundred thousand
            let either = rest.matches(['.', ',']).count() == 1 && rest.rsplit_once('.').is_some_and(|(_, d)| d.trim().len() == 3) && n >= 1000.0;
            number(n, unit, exact && !either)
        }
        Kind::Speed => {
            let low = t.to_lowercase();
            let (rest, unit) = SPEED.iter().find_map(|(end, u)| low.strip_suffix(end).map(|r| (r.trim().to_string(), *u))).unwrap_or((low.clone(), unit));
            let (n, exact) = decimal(&rest, false).filter(|(n, _)| *n >= 0.0)?;
            number(n, unit, exact)
        }
        Kind::Place => {
            let low = t.to_lowercase();
            let first = low.split('/').next()?.trim();
            let first = first.strip_prefix('p').unwrap_or(first).trim_start_matches(['#', '.']);
            let first = ["st", "nd", "rd", "th"].iter().find_map(|e| first.strip_suffix(e)).unwrap_or(first);
            let (n, exact) = decimal(first, true)?;
            if (1.0..100_000_000.0).contains(&n) { number(n, "", exact) } else { None }
        }
        Kind::Level => {
            let low = t.to_lowercase();
            let rest = ["level", "lvl.", "lvl", "lv.", "lv", "rank"].iter().find_map(|p| low.strip_prefix(p)).unwrap_or(&low);
            let (n, exact) = decimal(rest.split('/').next()?, true).filter(|(n, _)| *n >= 0.0)?;
            number(n, "", exact)
        }
        Kind::Count => {
            // 23/50: so many of all there are
            let t = t.split_once('/').filter(|(a, b)| [a, b].iter().all(|x| !x.trim().is_empty() && x.trim().chars().all(|c| c.is_ascii_digit() || " .,".contains(c)))).filter(|(a, b)| matches!((many(a, false), many(b, false)), (Some(a), Some(b)) if a.0 <= b.0)).map_or(t, |(a, _)| a);
            let (n, exact) = many(t, false)?; if n.fract() == 0.0 && n >= 0.0 { number(n, unit, exact) } else { None } }
        Kind::Number => { let (n, exact) = decimal(t, false)?; number(n, unit, exact) }
    }
}

/// The text as one of the known words. A letter alone may differ in size only.
fn grade(t: &str, words: &[String]) -> Option<(String, bool)> {
    if words.is_empty() { return (t.chars().count() <= 24).then(|| (t.to_string(), true)); }
    let is = |a: &str, b: &str| a.to_lowercase().split_whitespace().eq(b.to_lowercase().split_whitespace());
    if let Some(w) = words.iter().find(|w| is(w, t)) { return Some((w.clone(), true)); }
    let turned = match t { "5" | "$" => "S", "8" => "B", "0" => "D", "4" => "A", _ => return None };
    words.iter().find(|w| *w == turned).map(|w| (w.clone(), false))
}

/// A number with a shortening behind it: 12.5k, 1.2M, 3 million. A single B is a billion only for money; elsewhere it is an 8 read wrongly.
fn many(t: &str, money: bool) -> Option<(f64, bool)> {
    let low = t.trim().to_lowercase();
    for (end, by) in [("million", 1e6), ("mil", 1e6), ("m", 1e6), ("billion", 1e9), ("bn", 1e9), ("b", 1e9), ("k", 1e3)] {
        if end == "b" && !money { continue; }
        if let Some(r) = low.strip_suffix(end) {
            if r.trim_end().ends_with(|c: char| c.is_ascii_digit()) { return decimal(r, false).map(|(n, exact)| ((n * by).round(), exact)); }
        }
    }
    // without a shortening these are whole numbers with separators, unless a part of one or two digits shows a decimal
    decimal(&low, true).or_else(|| decimal(&low, false))
}

/// Reads digits with whatever separators the game uses. `whole` treats every separator as one for thousands.
fn decimal(t: &str, whole: bool) -> Option<(f64, bool)> {
    let t = t.trim();
    if !t.chars().any(|c| c.is_ascii_digit()) && !matches!(t, "O" | "o" | "l" | "I") { return None; }
    let (mut exact, mut s) = (true, String::new());
    // a word such as "Bios" is made of look-alikes too, so digits must be at least as many
    if t.chars().filter(|c| c.is_alphabetic()).count() > t.chars().filter(char::is_ascii_digit).count().max(1) { return None; }
    for (i, c) in t.chars().enumerate() {
        match c {
            '0'..='9' | '.' | ',' => s.push(c),
            '-' | '−' if i == 0 => s.push('-'),
            '+' if i == 0 => {}
            ' ' | '\u{a0}' | '\u{202f}' | '\'' | '’' => s.push(' '),
            // letters that screens and readers mix up with digits
            'O' | 'o' | 'Q' | 'q' => { exact = false; s.push('0'); }
            'l' | 'I' | 'i' | '|' | '!' => { exact = false; s.push('1'); }
            'S' | 's' => { exact = false; s.push('5'); }
            'B' | 'b' => { exact = false; s.push('8'); }
            'A' | 'a' if !s.is_empty() => { exact = false; s.push('4'); }
            'Z' | 'z' => { exact = false; s.push('2'); }
            _ => return None,
        }
    }
    let minus = s.starts_with('-');
    // ",284" is what is left of "1,284"
    if s.trim_start_matches('-').trim_start().starts_with(['.', ',']) { exact = false; }
    let s = s.trim_start_matches('-').trim().trim_end_matches(['.', ',']);
    let parts: Vec<&str> = s.split(['.', ',', ' ']).filter(|p| !p.is_empty()).collect();
    let signs: Vec<char> = s.chars().filter(|c| ".,".contains(*c)).collect();
    let grouped = parts.len() > 1 && parts[0].len() <= 3 && parts[1..].iter().all(|p| p.len() == 3);
    let n = if parts.len() == 1 { parts[0].parse().ok()? }
        else if whole {
            // 0.250 is no group of thousands
            if parts[0].starts_with('0') { return None; }
            if !grouped {
                // 12A50,300 or 12450,300: a sign was lost or misread, the digits are still in order
                if parts.last()?.len() != 3 { return None; }
                exact = false;
            }
            parts.concat().parse().ok()?
        } else {
            let last = parts.last()?;
            // 24,816.5 and 24.816,5: the last sign is the decimal one when it differs from the ones before; 1,284 has none
            let mixed = signs.len() > 1 && signs.last() != signs.first();
            let thousands = grouped && !mixed && (signs.len() != 1 || (signs[0] == ',' && parts[0] != "0"));
            if thousands { parts.concat().parse().ok()? }
            else {
                if signs.is_empty() || (parts.len() > 2 && !parts[1..parts.len() - 1].iter().all(|p| p.len() == 3)) { return None; }
                format!("{}.{}", parts[..parts.len() - 1].concat(), last).parse().ok()?
            }
        };
    let n: f64 = n;
    n.is_finite().then_some((if minus { -n } else { n }, exact))
}

/// 1:47.329, 1'47"329, 47.329 and 1:02:03.4 as seconds.
fn lap(t: &str) -> Option<(f64, bool)> {
    let mut exact = true;
    let s: String = t.chars().filter(|c| !c.is_whitespace()).map(|c| match c {
        '\'' | '’' | '′' => ':', '"' | '”' | '″' | ',' => '.',
        'O' | 'o' => { exact = false; '0' }, 'l' | 'I' | '|' => { exact = false; '1' }, 'S' => { exact = false; '5' }, 'B' => { exact = false; '8' },
        c => c,
    }).collect();
    let s = s.trim_end_matches('s').trim_matches(['.', ':']);
    if !s.chars().all(|c| c.is_ascii_digit() || ".:".contains(c)) { return None; }
    let mut parts: Vec<&str> = s.split(':').collect();
    let last = parts.pop()?;
    let (whole, rest) = last.split_once('.')?;
    if rest.contains('.') || rest.is_empty() || rest.len() > 4 || parts.len() > 2 || parts.iter().any(|p| p.is_empty()) { return None; }
    if parts.is_empty() {
        // 147.329 is 1:47.329 without its colon far more often than a lap of 147 seconds
        if whole.len() >= 3 {
            let (minutes, seconds) = whole.split_at(whole.len() - 2);
            let (m, s): (f64, f64) = (minutes.parse().ok()?, format!("{seconds}.{rest}").parse().ok()?);
            return (s < 60.0 && m < 60.0).then_some((m * 60.0 + s, false));
        }
        return last.parse().ok().map(|v| (v, exact));
    }
    if whole.len() != 2 { return None; }
    let mut sum: f64 = last.parse().ok()?;
    if sum >= 60.0 { return None; }
    for (i, p) in parts.iter().rev().enumerate() { sum += p.parse::<f64>().ok()? * 60_f64.powi(i as i32 + 1); }
    Some((sum, exact))
}

/// 312:45:10, 27 days 15:20:54, 312h 45m, 13 d 4 h, 312.5 hours or a bare number of hours, as seconds.
fn duration(t: &str) -> Option<(f64, bool)> {
    let low = t.trim().to_lowercase();
    // days in words, the rest as on a clock
    if let Some((days, clock)) = low.split_once(':').and_then(|(before, _)| before.rfind('d').map(|d| { let end = low[d..].find(|c: char| c.is_whitespace() || c.is_ascii_digit()).map_or(low.len(), |n| d + n); low.split_at(end) })) {
        let ((a, x), (b, y)) = (duration(days.trim_end_matches(','))?, duration(clock)?);
        return (b < 86400.0).then_some((a + b, x && y));
    }
    if low.contains(':') {
        let mut exact = true;
        let clean: String = low.chars().filter(|c| !c.is_whitespace()).map(|c| match c { 'o' => { exact = false; '0' } 'l' | 'i' => { exact = false; '1' } ',' | '.' => ' ', c => c }).collect();
        let parts: Vec<f64> = clean.split(':').map(|p| p.replace(' ', "").parse().ok()).collect::<Option<_>>()?;
        if parts.iter().skip(1).any(|p| *p >= 60.0) { return None; }
        return match parts[..] {
            // 31245:10 is 312:45:10 without its first colon
            [hm, s] if hm >= 10_000.0 => { let m = hm % 100.0; (m < 60.0).then_some(((hm / 100.0).floor() * 3600.0 + m * 60.0 + s, false)) }
            [h, m, s] => Some((h * 3600.0 + m * 60.0 + s, exact)), [h, m] => Some((h * 3600.0 + m * 60.0, exact)), [d, h, m, s] => Some((d * 86400.0 + h * 3600.0 + m * 60.0 + s, exact)), _ => None };
    }
    let (mut sum, mut any, mut exact, mut digits, mut word, mut last) = (0.0, false, true, String::new(), String::new(), 0.0);
    let mut add = |digits: &mut String, word: &mut String| -> Option<()> {
        if digits.trim().is_empty() { return word.trim().is_empty().then_some(()); }
        // "1 h 30" goes on in minutes
        let by = match word.trim().trim_end_matches('.') { "" if last == 86400.0 => 3600.0, "" if last == 3600.0 => 60.0, "" if last == 60.0 => 1.0, "d" | "day" | "days" => 86400.0, "" | "h" | "hr" | "hrs" | "hour" | "hours" => 3600.0, "m" | "min" | "mins" | "minute" | "minutes" => 60.0, "s" | "sec" | "secs" | "second" | "seconds" => 1.0, _ => return None };
        let (n, ok) = decimal(digits, false)?;
        sum += n * by; exact &= ok; any = true; last = by;
        digits.clear(); word.clear();
        Some(())
    };
    for c in low.chars() {
        if c.is_ascii_digit() || (".,".contains(c) && !digits.is_empty() && word.is_empty()) {
            if !word.trim().is_empty() { add(&mut digits, &mut word)?; }
            digits.push(c);
        } else if c.is_whitespace() { if word.is_empty() { digits.push(' '); } else { word.push(' '); } }
        else { word.push(c); }
    }
    add(&mut digits, &mut word)?;
    any.then_some((sum, exact))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn number(kind: Kind, text: &str) -> Option<(f64, String, bool)> { parse(kind, text, "", &[]).and_then(|p| p.value.number().map(|n| (n, p.unit, p.exact))) }

    #[test]
    fn numbers_are_read_however_the_game_writes_them() {
        for (kind, text, want, unit, exact) in [
            (Kind::Count, "1,284", 1284.0, "", true), (Kind::Count, "1.284", 1284.0, "", true), (Kind::Count, "1 284", 1284.0, "", true), (Kind::Count, "0", 0.0, "", true),
            (Kind::Count, "12.5k", 12500.0, "", true), (Kind::Count, "12B", 128.0, "", false), (Kind::Money, "$2B", 2e9, "$", true), (Kind::Money, "-$1,250", -1250.0, "$", true), (Kind::Money, "-1,250", -1250.0, "", true),
            (Kind::Distance, "0.250 km", 0.25, "km", true), (Kind::Distance, "812.345 km", 812_345.0, "km", false), (Kind::Distance, "812,345 km", 812_345.0, "km", true), (Kind::Count, "I,284", 1284.0, "", false), (Kind::Count, ",284", 284.0, "", false), (Kind::Count, "97", 97.0, "", true),
            (Kind::Number, "3.24", 3.24, "", true), (Kind::Number, "3,24", 3.24, "", true), (Kind::Number, "2,150", 2150.0, "", true), (Kind::Number, "0.284", 0.284, "", true),
            (Kind::Percent, "88%", 88.0, "%", true), (Kind::Percent, "88,5 %", 88.5, "%", true), (Kind::Percent, "880/0", 88.0, "%", false), (Kind::Percent, "88", 88.0, "%", true),
            (Kind::Money, "Cr. 12,450,300", 12_450_300.0, "Cr.", true), (Kind::Money, "$1.2M", 1_200_000.0, "$", true), (Kind::Money, "12A50,300", 12_450_300.0, "", false), (Kind::Money, "45,000 SP", 45_000.0, "SP", true),
            (Kind::Distance, "24,816.5 km", 24816.5, "km", true), (Kind::Distance, "24.816,5 km", 24816.5, "km", true), (Kind::Distance, "1,204 miles", 1204.0, "mi", true), (Kind::Distance, "512", 512.0, "", true), (Kind::Count, "23/50", 23.0, "", true), (Kind::Count, "1,204 / 2,000", 1204.0, "", true), (Kind::Distance, "921 yd", 921.0, "yd", true), (Kind::Distance, "1,204 yards", 1204.0, "yd", true),
            (Kind::Money, "₵ 13 868 332", 13_868_332.0, "₵", true), (Kind::Money, "C 172 ooo", 172_000.0, "", false), (Kind::Money, "e 163 848 477", 163_848_477.0, "", true),
            (Kind::Speed, "412.7 km/h", 412.7, "km/h", true), (Kind::Speed, "212 MPH", 212.0, "mph", true),
            (Kind::Place, "P3", 3.0, "", true), (Kind::Place, "1st", 1.0, "", true), (Kind::Place, "4/24", 4.0, "", true), (Kind::Level, "Level 45", 45.0, "", true), (Kind::Level, "45/100", 45.0, "", true),
        ] { assert_eq!(number(kind, text), Some((want, unit.into(), exact)), "{kind:?} {text}"); }
    }

    #[test]
    fn times_are_seconds() {
        for (kind, text, want, exact) in [
            (Kind::Lap, "1:47.329", 107.329, true), (Kind::Lap, "1'47\"329", 107.329, true), (Kind::Lap, "1:47,329", 107.329, true), (Kind::Lap, "58.7", 58.7, true), (Kind::Lap, "1:02:03.4", 3723.4, true),
            (Kind::Lap, "I :47.329", 107.329, false), (Kind::Lap, "147.329", 107.329, false), (Kind::Duration, "31245:10", 1_125_910.0, false),
            (Kind::Duration, "312:45:10", 1_125_910.0, true), (Kind::Duration, "312h 45m", 1_125_900.0, true), (Kind::Duration, "1,204 hours", 4_334_400.0, true), (Kind::Duration, "2 d 3 h", 183_600.0, true), (Kind::Duration, "12.5", 45_000.0, true), (Kind::Duration, "45 min", 2700.0, true), (Kind::Duration, "1 h 30", 5400.0, true), (Kind::Duration, "2 d 5", 190_800.0, true),
            (Kind::Duration, "27 days 15:20:54", 2_388_054.0, true), (Kind::Duration, "1 day 02:03", 93_780.0, true), (Kind::Duration, "3d 04:05:06", 273_906.0, true), (Kind::Duration, "00:21:55", 1315.0, true),
        ] {
            let (n, _, e) = number(kind, text).unwrap_or_else(|| panic!("{text}"));
            assert!((n - want).abs() < 0.0001 && e == exact, "{text}: {n} {e}");
        }
    }

    #[test]
    fn what_is_no_value_is_refused_instead_of_guessed() {
        for (kind, text) in [(Kind::Count, "Wins"), (Kind::Count, ""), (Kind::Count, "3.5"), (Kind::Count, "--"), (Kind::Count, "Bios 5"), (Kind::Number, "4 7"), (Kind::Percent, "140%"), (Kind::Lap, "1:75.000"), (Kind::Lap, "147"), (Kind::Lap, "--:--.---"), (Kind::Duration, "12:75"), (Kind::Duration, "soon"), (Kind::Number, "1.2.3.4"), (Kind::Place, "0"), (Kind::Money, "Garage"), (Kind::Money, "e money"), (Kind::Count, "9999999999999999"), (Kind::Count, "37/11"), (Kind::Count, "1/2/2026"), (Kind::Distance, "-40 km"), (Kind::Level, "-3"), (Kind::Duration, "2 days 30:00:00"), (Kind::Duration, "Monday 12:30")] {
            assert_eq!(parse(kind, text, "", &[]), None, "{kind:?} {text}");
        }
    }

    #[test]
    fn units_are_converted_and_never_mixed_up() {
        for (v, from, to, want) in [(100.0, "mi", "km", 160.9344), (921.0, "yd", "m", 842.1624), (250.0, "mph", "km/h", 402.336), (5.0, "", "km", 5.0), (3.0, "Cr.", "Cr.", 3.0)] { assert!((convert(v, from, to).unwrap() - want).abs() < 1e-9, "{v} {from} {to}"); }
        assert_eq!([1057.0, 999.0, -1_234_567.0, 23106.46, 0.0].map(grouped), ["1,057", "999", "-1,234,567", "23,106.5", "0"]);
        for (from, to) in [("km", "km/h"), ("Cr.", "$"), ("leagues", "km")] { assert_eq!(convert(1.0, from, to), None, "{from} {to}"); }
    }

    #[test]
    fn grades_are_only_the_ones_the_game_has() {
        let words = ["E", "D", "C", "B", "A", "A+", "S"].map(String::from);
        let read = |t| parse(Kind::Grade, t, "", &words).map(|p| (p.value, p.exact));
        assert_eq!(read("s"), Some((Value::Text("S".into()), true)));
        assert_eq!(read("A+"), Some((Value::Text("A+".into()), true)));
        assert_eq!(read("8"), Some((Value::Text("B".into()), false)));
        assert_eq!(read("X"), None);
    }

    #[test]
    fn values_are_kept_as_people_would_write_them() {
        assert_eq!(serde_json::to_string(&[Value::Number(1284.0), Value::Number(3.24), Value::Text("S".into())]).unwrap(), r#"[1284,3.24,"S"]"#);
        assert!(Value::Number(107.3291).same(&Value::Number(107.329)) && !Value::Number(97.0).same(&Value::Number(98.0)) && Value::Text("Pro-Am".into()).same(&Value::Text("PRO AM".into())));
    }
}
