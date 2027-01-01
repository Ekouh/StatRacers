//! Tables and data files a person has: CSV, JSON and XML with the names of the statistics in them.
//! Two shapes are understood: a list of names and values, and a table with one line per driver, season or game.
use super::{guess_for, labels::pair, Finding};
use crate::model::{normal::{narrows, value_of, Match, Names}, racer::{Group, LIMITS}, value::{plain, Kind, Value}};
use serde_json::Value as Json;

/// Rows of a CSV file. Commas, semicolons and tabs are recognised; quoted texts may hold any of them.
pub fn csv(text: &str) -> Vec<Vec<String>> {
    let t = text.trim_start_matches('\u{feff}');
    let first = t.lines().find(|l| !l.trim().is_empty()).unwrap_or_default();
    let sign = [',', ';', '\t'].into_iter().max_by_key(|s| first.matches(*s).count()).unwrap_or(',');
    let (mut rows, mut row, mut cell, mut quoted) = (Vec::new(), Vec::new(), String::new(), false);
    let mut chars = t.chars().peekable();
    let end = |row: &mut Vec<String>, cell: &mut String, rows: &mut Vec<Vec<String>>| { row.push(std::mem::take(cell).trim().to_string()); if row.iter().any(|c| !c.is_empty()) { rows.push(std::mem::take(row)); } else { row.clear(); } };
    while let Some(c) = chars.next() {
        match c {
            '"' if quoted && chars.peek() == Some(&'"') => { cell.push('"'); chars.next(); }
            '"' if quoted => quoted = false,
            '"' if cell.trim().is_empty() => { quoted = true; cell.clear(); }
            c if quoted => cell.push(c),
            c if c == sign => row.push(std::mem::take(&mut cell).trim().to_string()),
            '\r' => {}
            '\n' => end(&mut row, &mut cell, &mut rows),
            c => cell.push(c),
        }
        if rows.len() >= MOST_ROWS { break; }
    }
    end(&mut row, &mut cell, &mut rows);
    rows
}

const MOST_ROWS: usize = 5000;
const MOST_OTHERS: usize = 300;

/// One cell. JSON says itself what is a number; then its text is only for showing.
#[derive(Clone, Debug, Default, PartialEq)]
struct Cell { text: String, number: Option<f64> }
impl From<String> for Cell { fn from(text: String) -> Self { Self { text, number: None } } }

#[derive(Clone, Debug, Default, PartialEq)]
struct Pair { name: String, value: Cell, unit: String, group: Group }

#[derive(Debug, PartialEq)]
enum Shape { Pairs(Vec<Pair>), Lines(Vec<String>, Vec<Vec<Cell>>) }

/// What a file offers: one line needs no question, several need the person to say which is theirs.
#[derive(Debug, Default)]
pub struct Table { shape: Option<Shape>, pub lines: Vec<String> }

const NAMES: [&str; 7] = ["name", "statistic", "stat", "label", "field", "key", "title"];
const VALUES: [&str; 6] = ["value", "amount", "result", "score", "count", "total"];

impl Table {
    pub fn read(text: &str) -> Result<Self, String> {
        let t = text.trim_start_matches('\u{feff}').trim_start();
        // the result of one race is no table of a career: its reader compares it with the others who were in it
        if (t.starts_with('<') && t.contains("<rFactorXML")) || (t.starts_with('{') && [["\"players\"", "\"sessions\""], ["\"leaderBoardLines\"", "\"laps\""], ["\"session_results\"", "\"subsession_id\""]].iter().any(|k| k.iter().all(|k| t.contains(k)))) { return Err("it is the result of one race. Use \"Race results\" on the page of its game, where all of them are read together".into()); }
        let shape = if t.starts_with(['{', '[']) { from_json(&serde_json::from_str(t).map_err(|_| "it is damaged")?) } else if t.starts_with('<') { from_xml(t)? } else { from_rows(csv(t).into_iter().map(|r| r.into_iter().map(Cell::from).collect()).collect(), false) };
        let shape = shape.ok_or("no names with values were found in it")?;
        let lines = match &shape { Shape::Lines(_, r) if r.len() > 1 => r.iter().map(|r| r.iter().map(|c| c.text.as_str()).filter(|c| !c.is_empty()).take(4).collect::<Vec<_>>().join(" · ")).collect(), _ => vec![] };
        Ok(Self { shape: Some(shape), lines })
    }

    /// The values of the chosen line, or of the whole list, and how many had no room. Nobody looks through thousands of lines, so
    /// what is no known statistic ends at some point; the known ones are always there.
    pub fn findings(&self, known: &Names, line: usize) -> (Vec<Finding>, usize) {
        let pairs: Vec<Pair> = match &self.shape {
            Some(Shape::Pairs(p)) => p.clone(),
            Some(Shape::Lines(head, rows)) => rows.get(line).map(|r| head.iter().zip(r).map(|(n, v)| Pair { name: n.clone(), value: v.clone(), ..Pair::default() }).collect()).unwrap_or_default(),
            None => vec![],
        };
        // "Races/Wins" beside "37/11"
        let split = |p: Pair| if p.name.contains('/') && p.value.number.is_none() { pair(&p.name, &p.value.text).into_iter().map(|(name, text)| Pair { name, value: text.into(), ..p.clone() }).collect() } else { vec![p] };
        let (mut out, mut others, mut left) = (Vec::new(), 0, 0);
        for f in pairs.into_iter().filter(|p| !p.name.is_empty()).flat_map(split).map(|p| finding(known, p)) {
            if f.stat.is_none() { others += 1; if others > MOST_OTHERS { left += 1; continue; } }
            out.push(f);
        }
        (out, left)
    }
}

/// Texts that stand for "nothing here".
pub fn nothing(t: &str) -> bool { matches!(plain(t).as_str(), "" | "na" | "null" | "none" | "nil" | "unknown") }

fn finding(known: &Names, p: Pair) -> Finding {
    let text = p.value.text.clone();
    let base = Finding { group: p.group, label: tidy(&p.name), said: p.name.clone(), seen: text.clone(), ..Finding::default() };
    let whole = if p.unit.is_empty() { text.clone() } else { format!("{text} {}", p.unit) };
    let mut found = if base.group == Group::Statistic { named(known, &p, &text, &whole, &base) } else { None };
    if let Some((m, f)) = &mut found { f.sure = f.sure.min(if m.career || m.single { 70 } else { 100 }); if f.note.is_empty() { f.note = m.note().into(); } }
    if let Some((_, f)) = found { return f; }
    if nothing(&text) && base.group.speaks() { return Finding { sure: 100, seen: String::new(), ..base }; }
    if nothing(&text) { return Finding { kind: Kind::Text, sure: 0, note: "The file has no value for it.".into(), ..base }; }
    let (kind, value, unit) = match p.value.number { Some(n) if p.unit.is_empty() => (if n.fract() == 0.0 { Kind::Count } else { Kind::Number }, Value::Number(n), String::new()), _ => guess_for(&base.label, &whole) };
    let note = known.part_of(&base.label).map_or_else(|| "Not in the list of this game. Tick it to keep it as an entry of your own.".to_string(), |s| format!("This looks like only a part of {}, so it is kept apart.", s.name));
    Finding { kind, value: Some(value), unit, sure: 70, note, ..base }
}

/// The value for a statistic of the list, if the name means one.
fn named(known: &Names, p: &Pair, text: &str, whole: &str, base: &Finding) -> Option<(Match, Finding)> {
    let m = known.of(&p.name, true).or_else(|| known.of(&base.label, true))?;
    let (s, base) = (&known.stats[m.stat], base.clone());
    Some((m, {
        // the unit still has to be read; only the number needs no guessing
        let ratio = s.kind == Kind::Percent && p.value.number.is_some_and(|n| n > 0.0 && n <= 1.0) && p.name.to_lowercase().contains("ratio");
        let timed = s.kind == Kind::Duration && value_of(s, &base.label, "1").is_some_and(|v| v.value.number() != Some(3600.0));
        if let Some((v, sure)) = p.value.number.filter(|_| !ratio && !timed).and_then(|n| plainly(s.kind, n)) {
            let unit = value_of(s, &base.label, &format!("1 {}", p.unit)).map_or_else(|| s.unit.clone(), |u| u.unit);
            return Some((m, Finding { stat: Some(s.id.clone()), kind: s.kind, value: Some(Value::Number(v)), unit, sure, ..base }));
        }
        if nothing(text) { return Some((m, Finding { stat: Some(s.id.clone()), kind: s.kind, sure: 100, note: "The file has no value for it.".into(), ..base })); }
        // 107.329 is no number of anything, and not 107,329 either
        let whole_number = p.value.number.is_none_or(|n| n.fract() == 0.0) || !matches!(s.kind, Kind::Count | Kind::Level | Kind::Place);
        match value_of(s, &base.label, whole).or_else(|| value_of(s, &base.label, text)).filter(|_| whole_number) {
            Some(v) => Finding { stat: Some(s.id.clone()), kind: s.kind, value: Some(v.value), unit: v.unit, sure: if v.exact { 100 } else { 60 }, ..base },
            None => Finding { stat: Some(s.id.clone()), kind: s.kind, sure: 0, note: format!("\"{text}\" could not be understood."), ..base },
        }
    }))
}

/// What a bare number means for a statistic. Nothing if it is no number at all, such as a grade.
fn plainly(kind: Kind, n: f64) -> Option<(f64, u8)> {
    match kind {
        Kind::Text | Kind::Grade => None,
        Kind::Count | Kind::Level | Kind::Place => (n.fract() == 0.0 && n >= 0.0).then_some((n, 100)),
        Kind::Percent => (0.0..=100.0).contains(&n).then_some((n, 100)),
        // seconds are usual, but nobody says so
        Kind::Lap => (n > 5.0 && n < 3600.0).then_some((n, 60)),
        // hours, as when a person types it; it could be minutes or seconds
        Kind::Duration => (n >= 0.0).then_some((n * 3600.0, 60)),
        _ => Some((n, 100)),
    }
}

/// `races_won` and `racesWon` as "Races won".
fn tidy(name: &str) -> String {
    let mut out = String::new();
    let mut before = ' ';
    for c in name.trim().chars() {
        if c == '_' || c.is_whitespace() { if !out.ends_with(' ') { out.push(' '); } }
        else if c.is_uppercase() && before.is_lowercase() && !name.contains(' ') { out.push(' '); out.extend(c.to_lowercase()); }
        else { out.push(c); }
        before = c;
    }
    let mut c = out.trim().chars();
    c.next().map(|f| f.to_uppercase().chain(c).take(LIMITS.stat).collect()).unwrap_or_default()
}

fn group(t: &str) -> Group { match plain(t).as_str() { "record" | "records" | "personalrecord" => Group::Record, "achievement" | "achievements" => Group::Achievement, "vehicle" | "vehicles" | "car" => Group::Vehicle, _ => Group::Statistic } }

/// `named` when the first line is known to be headings.
fn from_rows(rows: Vec<Vec<Cell>>, named: bool) -> Option<Shape> {
    let head: Vec<String> = rows.first()?.iter().map(|c| c.text.clone()).collect();
    let at = |names: &[&str]| head.iter().position(|h| names.contains(&plain(h).as_str()));
    if let (Some(n), Some(v)) = (at(&NAMES), at(&VALUES)) {
        let (unit, kind) = (at(&["unit"]), at(&["group", "type", "category"]));
        let cell = |r: &[Cell], i: Option<usize>| i.and_then(|i| r.get(i)).cloned().unwrap_or_default();
        return Some(Shape::Pairs(rows[1..].iter().map(|r| Pair { name: cell(r, Some(n)).text, value: cell(r, Some(v)), unit: cell(r, unit).text, group: group(&cell(r, kind).text) }).collect())).filter(|s| !matches!(s, Shape::Pairs(p) if p.is_empty()));
    }
    // two columns are names and values, unless both cells of the first line are headings of a one-line table
    let digits = |s: &str| s.chars().any(|c| c.is_ascii_digit());
    if !named && rows.iter().all(|r| r.len() == 2) && (rows.len() != 2 || digits(&rows[0][1].text)) { return Some(Shape::Pairs(rows.into_iter().map(|r| { let mut r = r.into_iter(); Pair { name: r.next().unwrap_or_default().text, value: r.next().unwrap_or_default(), ..Pair::default() } }).collect())); }
    if rows.len() < 2 || head.len() < 2 { return None; }
    Some(Shape::Lines(head, rows.into_iter().skip(1).collect()))
}

fn words(v: &Json) -> Option<Cell> { match v { Json::String(s) => Some(s.clone().into()), Json::Number(n) => Some(Cell { text: n.to_string(), number: n.as_f64() }), Json::Bool(b) => Some(String::from(if *b { "Yes" } else { "No" }).into()), Json::Null => Some(Cell::default()), _ => None } }

fn from_json(v: &Json) -> Option<Shape> {
    // a list of objects anywhere is a table, or a list of names and values
    if let Json::Array(a) = v {
        let mut head: Vec<String> = Vec::new();
        for o in a.iter().take(MOST_ROWS).filter_map(Json::as_object) { for k in o.keys() { if !head.contains(k) && head.len() < 200 { head.push(k.clone()); } } }
        if head.is_empty() { return None; }
        let mut rows: Vec<Vec<Cell>> = vec![head.iter().cloned().map(Cell::from).collect()];
        rows.extend(a.iter().take(MOST_ROWS).filter_map(Json::as_object).map(|o| head.iter().map(|k| o.get(k).and_then(words).unwrap_or_default()).collect()));
        // one object in a list is simply that object
        if rows.len() == 2 { return Some(Shape::Lines(head, vec![rows.remove(1)])); }
        return from_rows(rows, true);
    }
    let mut out = Vec::new();
    fn walk(v: &Json, inside: &str, deep: u8, out: &mut Vec<Pair>) {
        let Some(o) = v.as_object() else { return };
        for (k, v) in o {
            if out.len() > MOST_ROWS { return; }
            if let Some(t) = words(v) {
                // a name that says too little alone gets the one around it
                let short = narrows(inside, k) || NAMES.contains(&plain(k).as_str()) || VALUES.contains(&plain(k).as_str()) || out.iter().any(|p| p.name == *k);
                out.push(Pair { name: if short && !inside.is_empty() { format!("{inside} {k}") } else { k.clone() }, value: t, ..Pair::default() });
            } else if deep < 5 { let of = if narrows(inside, k) { format!("{inside} {k}") } else { k.clone() }; walk(v, &of, deep + 1, out); }
        }
    }
    walk(v, "", 0, &mut out);
    // {"exported": "…", "drivers": [ … ]}: the list is what the file is about, unless there are many numbers beside it
    let numbers = out.iter().filter(|p| p.value.number.is_some()).count();
    for list in v.as_object().into_iter().flat_map(|o| o.values()).filter(|x| x.is_array()) {
        match from_json(list) {
            Some(Shape::Pairs(p)) => out.extend(p),
            Some(lines) if numbers < 3 => return Some(lines),
            _ => {}
        }
    }
    (!out.is_empty()).then_some(Shape::Pairs(out))
}

fn from_xml(t: &str) -> Result<Option<Shape>, String> {
    let doc = roxmltree::Document::parse(t).map_err(|_| "it is damaged")?;
    // turned into the same form as JSON: attributes and simple elements are values, repeated elements a list
    fn object(n: roxmltree::Node, deep: u8) -> Json {
        let mut o = serde_json::Map::new();
        for a in n.attributes() { o.insert(a.name().into(), a.value().into()); }
        let kids: Vec<_> = n.children().filter(|c| c.is_element()).collect();
        if deep < 8 {
            for k in &kids {
                let name = k.tag_name().name();
                let plain = k.attributes().len() == 0 && !k.children().any(|c| c.is_element());
                let v = if plain { Json::String(k.text().unwrap_or_default().trim().into()) } else { object(*k, deep + 1) };
                match o.get_mut(name) { Some(Json::Array(a)) => a.push(v), Some(old) => { let first = old.take(); *old = Json::Array(vec![first, v]); } None => { o.insert(name.into(), v); } }
            }
        }
        if kids.is_empty() { if let Some(t) = n.text().map(str::trim).filter(|t| !t.is_empty()) { o.insert("value".into(), t.into()); } }
        Json::Object(o)
    }
    Ok(from_json(&object(doc.root_element(), 0)))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::{games::{registry, Stat}, normal::Learned};

    fn heat() -> Vec<Stat> { registry().game("nfs-heat").unwrap().all().cloned().collect() }
    fn read(t: &str, line: usize) -> Vec<(Option<String>, String, Option<Value>, u8)> { { let (s, l) = (heat(), Learned::new()); Table::read(t).unwrap().findings(&Names::new(&s, &l), line).0 }.into_iter().map(|f| (f.stat, f.label, f.value, f.sure)).collect() }
    fn n(v: f64) -> Option<Value> { Some(Value::Number(v)) }

    #[test]
    fn lists_of_names_and_values() {
        let want = [(Some("races".to_string()), "Races".to_string(), n(1284.0), 100), (Some("wins".into()), "Race wins".into(), n(0.0), 100), (None, "Longest wheelie".into(), n(412.0), 70)];
        for t in ["Statistic;Value\nRaces;1.284\nRace wins;0\nLongest wheelie;412\n", "Races,\"1,284\"\r\nRace wins,0\r\nLongest wheelie,412", "[{\"name\":\"Races\",\"value\":1284},{\"name\":\"Race wins\",\"value\":0},{\"name\":\"Longest wheelie\",\"value\":412}]", "{\"stats\":{\"races\":1284,\"race_wins\":0},\"longestWheelie\":412}",
            "<driver><stat name=\"Races\" value=\"1,284\"/><stat name=\"Race wins\" value=\"0\"/><stat name=\"Longest wheelie\" value=\"412\"/></driver>", "<driver><Races>1284</Races><RaceWins>0</RaceWins><LongestWheelie>412</LongestWheelie></driver>"] {
            let mut got = read(t, 0);
            got.sort_by_key(|g| want.iter().position(|w| w.0 == g.0));
            assert_eq!(got, want, "{t}");
        }
    }

    #[test]
    fn a_part_in_a_file_is_not_the_whole() {
        let known = |t: &str| read(t, 0).into_iter().filter_map(|x| Some((x.0?, x.2.and_then(|v| v.number())?))).collect::<Vec<_>>();
        let two = |a: f64, b: f64| vec![("races".to_string(), a), ("wins".to_string(), b)];
        assert_eq!(known(r#"{"online":{"wins":3,"races":40}}"#), []);
        assert_eq!(known(r#"{"stats":{"online":{"totals":{"wins":3,"races":40}}}}"#), []);
        assert_eq!(known(r#"{"offline":{"races":60,"wins":10},"online":{"races":40,"wins":3},"total":{"races":100,"wins":13}}"#), two(100.0, 13.0));
        assert_eq!(known("Statistic,Value\nRaces/Wins,37/11\nWins A,12\nStars,214"), two(37.0, 11.0));
        assert_eq!(known("Statistic,Total,Percent\nRaces,312,100%\nWins,97,31%"), two(312.0, 97.0));
        // a lap time is no number of laps, and 312.5 no number of races
        assert_eq!(known(r#"{"fastest_lap":107.329,"races":312.5}"#), []);
    }

    #[test]
    fn a_long_table_loses_nothing_that_is_known_and_says_what_it_leaves_out() {
        let t = format!("Statistic,Value\n{}Wins,97\nRaces,312\n", (0..320).map(|i| format!("Thing {i},{i}\n")).collect::<String>());
        let (s, l) = (heat(), Learned::new());
        let start = std::time::Instant::now();
        let (found, left) = Table::read(&t).unwrap().findings(&Names::new(&s, &l), 0);
        assert_eq!((found.len(), left, found.iter().filter(|f| f.stat.is_some()).count()), (302, 20, 2));
        assert!(start.elapsed().as_secs() < 2, "{:?}", start.elapsed());
    }

    #[test]
    fn a_table_with_many_drivers_asks_whose_line_it_is() {
        let t = "Driver,Races,Wins,Distance\nLily,20,3,\"1,204 miles\"\nBo,18,n/a,soon\n";
        let table = Table::read(t).unwrap();
        assert_eq!(table.lines, ["Lily · 20 · 3 · 1,204 miles", "Bo · 18 · n/a · soon"]);
        let bo = read(t, 1);
        // "not there" and "not understood" are neither zero nor a guess
        assert_eq!((bo[1].clone(), bo[2].2.clone(), bo[2].3), ((Some("races".into()), "Races".into(), n(18.0), 100), None, 100));
        assert_eq!((bo[3].2.clone(), bo[3].3), (None, 0));
        let (s, l) = (heat(), Learned::new());
        assert_eq!(table.findings(&Names::new(&s, &l), 0).0[3].unit, "mi");
        assert!(table.findings(&Names::new(&[], &l), 9).0.is_empty());
    }

    #[test]
    fn numbers_of_a_json_file_are_taken_as_they_are() {
        let got = read(r#"{"player":"Lily","exported":"2026-12-01","distance":812.345,"best sector":31.402,"races":1284,"statistics":[{"name":"Wins","value":97},{"name":"Top speed","value":412.125,"unit":"mph"}]}"#, 0);
        let of = |name: &str| got.iter().find(|g| g.1 == name).map(|g| (g.2.clone(), g.3)).unwrap_or_else(|| panic!("{name}: {got:?}"));
        assert_eq!((of("Distance"), of("Best sector"), of("Races"), of("Wins"), of("Top speed")), ((n(812.345), 100), (n(31.402), 70), (n(1284.0), 100), (n(97.0), 100), (n(412.125), 100)));
        // the drivers of a season, with a line about the file before them
        assert_eq!(Table::read(r#"{"season":2026,"drivers":[{"name":"Lily","wins":3},{"name":"Bo","wins":1}]}"#).unwrap().lines, ["Lily · 3", "Bo · 1"]);
    }

    #[test]
    fn damaged_files_are_refused() {
        for t in ["", "{", "[]", "[1,2]", "<a><b></a>", "hello", "{}", "<a/>", "<?xml version=\"1.0\"?>\n<rFactorXML version=\"1.0\"><RaceResults><DateTime>1700000000</DateTime></RaceResults></rFactorXML>", "{\"players\":[],\"sessions\":[],\"track\":\"monza\",\"laps\":4}"] { assert!(Table::read(t).is_err(), "{t}"); }
        assert_eq!(csv("a,\"b \"\"c\"\", d\"\n\n1,2"), [["a", "b \"c\", d"], ["1", "2"]]);
    }
}
