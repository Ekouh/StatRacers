//! Readers for the files games write themselves. Each knows one form of file, opens files only for reading, and looks only
//! in the folder the game uses or the one the person chose.
use super::{laps::{digest, Lap}, races::{record, Driver, Person, Session, What}, Finding};
use crate::{model::{games::Game, value::{plain, Kind, Value}}, storage::{self, clock, folders}};
use serde::Serialize;
use serde_json::Value as Json;
use std::{collections::{BTreeMap, HashSet}, fs, path::{Path, PathBuf}, time::UNIX_EPOCH};

pub struct Reader {
    pub id: &'static str,
    /// What the person chooses, and what they get.
    pub name: &'static str,
    pub about: &'static str,
    /// The person downloads the files themselves and picks them; there is no folder of the game.
    pub picked: bool,
    places: fn(&Game) -> Vec<PathBuf>,
    /// Whether a file could be one of these, by its name.
    fits: fn(&str) -> bool,
    read: fn(&Path, &str) -> Result<Read, String>,
}

/// What one file held.
#[derive(Default)]
pub struct Read { pub sessions: Vec<Session>, pub direct: Vec<(Person, Finding)> }

pub const READERS: [Reader; 6] = [
    Reader { id: "ac-results", name: "Race results", about: "Races, wins, podiums, laps and best laps, and how you compare with the others, from the results the game or Content Manager kept.", picked: false, places: |_| { let mut p = from(folders::documents(), &["Assetto Corsa/out"]); p.extend(from(local(), &["AcTools Content Manager/Progress/Sessions"])); p }, fits: |n| n.ends_with(".json"), read: ac_results },
    Reader { id: "ac-bests", name: "Personal bests", about: "Your best lap for every car and track.", picked: false, places: |_| from(folders::documents(), &["Assetto Corsa"]), fits: |n| n == "personalbest.ini", read: ac_bests },
    Reader { id: "acc-results", name: "Race results", about: "Races, wins, podiums, laps and best laps, and how you compare with the others, from the results the game kept.", picked: false, places: |_| { let mut p = from(folders::documents(), &["Assetto Corsa Competizione/Results"]); p.extend(from(local(), &["AC2/Saved"])); p }, fits: |n| n.ends_with(".json"), read: acc_results },
    Reader { id: "rfactor-xml", name: "Race results", about: "Races, wins, podiums, pole positions, laps, distance and best laps, and how you compare with the others, from the game's results folder.", picked: false, places: rfactor_places, fits: |n| n.ends_with(".xml"), read: rfactor },
    Reader { id: "iracing-results", name: "Downloaded results", about: "On the iRacing site: Results & Stats, Results Archive, choose the dates, then download the list as JSON or CSV. Single races work too.", picked: true, places: |_| vec![], fits: |n| n.ends_with(".json") || n.ends_with(".csv"), read: iracing },
    Reader { id: "steam-local", name: "Steam play time", about: "The time Steam on this PC counted for this game.", picked: false, places: steam_places, fits: |n| n == "localconfig.vdf", read: |_, _| Err("the game is needed".into()) },
];

pub fn reader(id: &str) -> Option<&'static Reader> { READERS.iter().find(|r| r.id == id) }

/// The readers that make sense for this game on this platform.
pub fn readers_for(game: &Game, platform: &str) -> Vec<&'static Reader> {
    if platform != "PC" && !platform.is_empty() { return READERS.iter().filter(|r| r.picked && game.files.iter().any(|f| f == r.id)).collect(); }
    READERS.iter().filter(|r| game.files.iter().any(|f| f == r.id) || (r.id == "steam-local" && game.steam.is_some())).collect()
}

fn from(base: Option<PathBuf>, inside: &[&str]) -> Vec<PathBuf> { base.into_iter().flat_map(|b| inside.iter().map(move |i| i.split('/').fold(b.clone(), |p, part| p.join(part)))).collect() }

/// Where programs keep what belongs to this PC.
fn local() -> Option<PathBuf> { std::env::var_os("LOCALAPPDATA").map(Into::into) }

fn rfactor_places(g: &Game) -> Vec<PathBuf> {
    let mut p = match g.id.as_str() {
        "rfactor-2" => from(folders::documents(), &["rFactor2/UserData/Log/Results"]),
        "automobilista" => from(folders::documents(), &["Automobilista/userdata/LOG/Results"]),
        _ => vec![],
    };
    if let (Some(s), Some(id)) = (folders::steam(), g.steam) { p.extend(from(folders::steam_game(&s, id), &["UserData/Log/Results"])); }
    p
}

fn steam_places(_: &Game) -> Vec<PathBuf> {
    let Some(users) = folders::steam().and_then(|s| fs::read_dir(s.join("userdata")).ok()) else { return vec![] };
    users.flatten().map(|u| u.path().join("config")).filter(|c| c.join("localconfig.vdf").is_file()).collect()
}

impl Reader {
    /// Whether a file the person has chosen or dropped could be one of these.
    pub fn knows(&self, file: &Path) -> bool { self.picked || (self.fits)(&file.file_name().unwrap_or_default().to_string_lossy().to_lowercase()) }
    /// The game's folders that exist on this PC.
    pub fn places(&self, game: &Game) -> Vec<PathBuf> { (self.places)(game).into_iter().filter(|p| p.is_dir()).collect() }
}

/// What a look into folders and files gave, before it is known who the person is.
#[derive(Default, Serialize)]
pub struct Scan {
    /// Files that were understood.
    pub read: usize,
    /// Files that were not, and why. The first few are enough.
    pub refused: Vec<String>,
    pub people: Vec<Person>,
    pub files: Vec<PathBuf>,
    #[serde(skip)]
    pub sessions: Vec<Session>,
    #[serde(skip)]
    pub direct: Vec<(Person, Finding)>,
    /// Older files that were not looked at, because there are so many.
    pub left: usize,
}

const MOST_FILES: usize = 4000;
const MOST_BYTES: u64 = 40 << 20;

/// Files that fit, with the time they were changed: in the folder itself and one level below, never further.
fn files(place: &Path, fits: fn(&str) -> bool, deeper: bool, out: &mut Vec<(PathBuf, u64)>) {
    let Ok(list) = fs::read_dir(place) else { return };
    for f in list.flatten() {
        if out.len() >= 50 * MOST_FILES { return; }
        let Ok(kind) = f.file_type() else { continue };
        if kind.is_dir() { if deeper { files(&f.path(), fits, false, out); } continue; }
        if kind.is_file() && fits(&f.file_name().to_string_lossy().to_lowercase()) { out.push((f.path(), f.metadata().ok().and_then(|m| m.modified().ok()).and_then(|t| t.duration_since(UNIX_EPOCH).ok()).map_or(0, |d| d.as_secs()))); }
    }
}

/// Reads everything that fits in these places. A file that is damaged or belongs to something else is counted, never fatal.
pub fn scan(reader: &Reader, game: &Game, places: &[PathBuf]) -> Scan {
    let mut list = Vec::new();
    for p in places { if p.is_file() { list.push((p.clone(), 0)); } else { files(p, reader.fits, reader.id != "steam-local", &mut list); } }
    list.sort_by_key(|f| std::cmp::Reverse(f.1));
    let mut out = Scan { left: list.len().saturating_sub(MOST_FILES), ..Scan::default() };
    for (f, _) in list.into_iter().take(MOST_FILES) {
        let read = match fs::metadata(&f) {
            Ok(m) if m.len() > MOST_BYTES => Err("it is too large".into()),
            Err(e) => Err(storage::plain(&e)),
            Ok(_) => storage::read_text(&f).and_then(|t| if reader.id == "steam-local" { steam(&f, &t, game) } else { (reader.read)(&f, &t) }),
        };
        match read {
            Ok(r) if !r.sessions.is_empty() || !r.direct.is_empty() => { out.read += 1; out.sessions.extend(r.sessions); out.direct.extend(r.direct); out.files.push(f); }
            Ok(_) => {}
            Err(e) => out.refused.push(format!("{}: {e}", f.file_name().unwrap_or_default().to_string_lossy())),
        }
    }
    out.people = super::races::people(&out.sessions);
    for (p, _) in &out.direct { if !p.id.is_empty() && !out.people.iter().any(|o| o.id == p.id) { out.people.push(p.clone()); } }
    out
}

impl Scan {
    /// The findings for the names the person says are theirs.
    pub fn findings(&self, game: &Game, who: &[String]) -> (Vec<Finding>, Vec<String>) {
        let (mut f, mut notes) = super::races::tally(game, &self.sessions, who);
        for (_, d) in self.direct.iter().filter(|(p, _)| p.id.is_empty() || who.contains(&p.id)) { super::races::keep_best(&mut f, d.clone()); }
        if self.left > 0 { notes.push(format!("There are very many files. The newest {MOST_FILES} were read, {} older ones were left out.", self.left)); }
        (f, notes)
    }
}

// ---------------------------------------------------------------- small helpers

fn json(text: &str) -> Result<Json, String> { serde_json::from_str(text.trim_start_matches('\u{feff}')).map_err(|_| "it is damaged".into()) }
fn text(v: &Json, key: &str) -> String { match &v[key] { Json::String(s) => s.trim().to_string(), Json::Number(n) => n.to_string(), _ => String::new() } }
fn number(v: &Json, key: &str) -> Option<f64> { match &v[key] { Json::Number(n) => n.as_f64(), Json::String(s) => s.trim().parse().ok(), _ => None } }
fn list(v: &Json) -> &[Json] { v.as_array().map_or(&[], |a| a) }
fn changed(f: &Path) -> Option<i64> { Some(fs::metadata(f).ok()?.modified().ok()?.duration_since(UNIX_EPOCH).ok()?.as_secs() as i64) }
/// A lap in seconds from thousandths. Zero, negative numbers and anything over an hour mean "none".
fn thousandths(ms: Option<f64>) -> Option<f64> { ms.filter(|t| *t > 0.0 && *t < 3_600_000.0 && *t != 99_999.0).map(|t| t / 1000.0) }
/// The same for a whole race, which may take a day.
fn thousandths_of(ms: Option<f64>) -> f64 { ms.filter(|t| *t > 0.0 && *t < 2e8).map_or(0.0, |t| t / 1000.0) }
fn least(times: impl Iterator<Item = f64>) -> Option<f64> { times.fold(None, |m: Option<f64>, t| Some(m.map_or(t, |m| m.min(t)))) }

/// `ks_porsche_911_gt3_r` as "Porsche 911 GT3 R".
fn nice(id: &str) -> String {
    const MARKS: [&str; 16] = ["bmw", "amg", "gt", "gtr", "sls", "rs", "rsr", "ktm", "tcr", "lms", "gte", "gto", "sf", "wec", "vw", "ii"];
    id.trim_start_matches("ks_").split(['_', ' ', '-']).filter(|w| !w.is_empty()).map(|w| {
        if w.chars().any(|c| c.is_ascii_digit()) || MARKS.contains(&w.to_lowercase().as_str()) || w.len() == 1 { return w.to_uppercase(); }
        let mut c = w.chars();
        c.next().map(|f| f.to_uppercase().chain(c).collect::<String>()).unwrap_or_default()
    }).collect::<Vec<_>>().join(" ")
}

// ---------------------------------------------------------------- Assetto Corsa

fn ac_results(file: &Path, t: &str) -> Result<Read, String> {
    let v = json(t)?;
    let players = list(&v["players"]);
    if players.is_empty() || !v["sessions"].is_array() { return Err("it holds no Assetto Corsa result".into()); }
    let when = changed(file);
    let me = text(&players[0], "name");
    let sessions = list(&v["sessions"]).iter().filter_map(|s| {
        let what = match number(s, "type")? as i64 { 3 => What::Race, 2 => What::Qualifying, 1 | 4 | 5 => What::Practice, _ => return None };
        let laps = |car: usize| list(&s["laps"]).iter().filter(move |l| number(l, "car") == Some(car as f64));
        let cuts = list(&s["laps"]).iter().all(|l| l["cuts"].is_number());
        let drivers = players.iter().enumerate().map(|(i, p)| {
            let name = text(p, "name");
            let counted = laps(i).count() as u32;
            // the clock of each car starts with the race. After a lap without a time nobody knows it any more
            let mut clock = Some(0.0);
            let own: Vec<Lap> = laps(i).enumerate().map(|(n, l)| { let time = thousandths(number(l, "time")); clock = clock.and_then(|c| Some(c + time?)); Lap { n: n as u32 + 1, time, valid: number(l, "cuts").unwrap_or(0.0) == 0.0, pit: false, end: clock } }).collect();
            Driver { valid: (cuts && counted > 0).then(|| own.iter().filter(|l| l.valid && l.time.is_some()).count() as u32), list: own, id: name.clone(), name, car: nice(&text(p, "car")), laps: s["lapstotal"][i].as_u64().map_or(counted, |n| n.min(100_000) as u32), best: least(laps(i).filter_map(|l| thousandths(number(l, "time")))), place: list(&s["raceResult"]).iter().position(|c| c.as_u64() == Some(i as u64)).map(|p| p as u32 + 1), finished: true, ..Driver::default() }
        }).collect::<Vec<_>>();
        let mut s = Session { what, when, track: nice(&text(&v, "track")), drivers, me: Some(me.clone()).filter(|m| !m.is_empty()), ..Session::default() };
        digest(&mut s);
        Some(s)
    }).collect();
    Ok(Read { sessions, direct: vec![] })
}

fn ac_bests(_: &Path, t: &str) -> Result<Read, String> {
    let (mut out, mut place) = (Read::default(), None::<(String, String)>);
    let mut when = None;
    for l in t.lines().map(str::trim) {
        if let Some(s) = l.strip_prefix('[').and_then(|s| s.strip_suffix(']')) { place = s.split_once('@').map(|(car, track)| (nice(&car.to_lowercase()), nice(&track.to_lowercase()))); when = None; continue; }
        let Some((k, v)) = l.split_once('=') else { continue };
        let Ok(n) = v.trim().parse::<f64>() else { continue };
        if k.trim().eq_ignore_ascii_case("DATE") { when = (n > 1.0).then_some((n / 1000.0) as i64); }
        if k.trim().eq_ignore_ascii_case("TIME") { if let (Some((car, track)), Some(time)) = (&place, thousandths(Some(n))) { out.direct.push((Person { id: String::new(), name: String::new(), sessions: 0, me: true }, record(track, car, time, when))); } }
    }
    if out.direct.is_empty() && !t.trim().is_empty() { return Err("it holds no best laps".into()); }
    Ok(out)
}

// ---------------------------------------------------------------- Assetto Corsa Competizione

const ACC_CARS: [(i64, &str); 54] = [
    (0, "Porsche 991 GT3 R"), (1, "Mercedes-AMG GT3"), (2, "Ferrari 488 GT3"), (3, "Audi R8 LMS"), (4, "Lamborghini Huracan GT3"), (5, "McLaren 650S GT3"), (6, "Nissan GT-R GT3 2018"), (7, "BMW M6 GT3"), (8, "Bentley Continental 2018"), (9, "Porsche 991 II GT3 Cup"),
    (10, "Nissan GT-R GT3 2015"), (11, "Bentley Continental 2015"), (12, "Aston Martin V12 GT3"), (13, "Lamborghini Gallardo R-EX"), (14, "Emil Frey Jaguar G3"), (15, "Lexus RC F GT3"), (16, "Lamborghini Huracan Evo"), (17, "Honda NSX GT3"), (18, "Huracan Super Trofeo"), (19, "Audi R8 LMS Evo"),
    (20, "Aston Martin V8 GT3"), (21, "Honda NSX GT3 Evo"), (22, "McLaren 720S GT3"), (23, "Porsche 991 II GT3 R"), (24, "Ferrari 488 GT3 Evo"), (25, "Mercedes-AMG GT3 2020"), (26, "Ferrari 488 Challenge Evo"), (27, "BMW M2 CS Racing"), (28, "Porsche 992 GT3 Cup"), (29, "Huracan Super Trofeo Evo2"),
    (30, "BMW M4 GT3"), (31, "Audi R8 LMS Evo II"), (32, "Ferrari 296 GT3"), (33, "Lamborghini Huracan Evo2"), (34, "Porsche 992 GT3 R"), (35, "McLaren 720S GT3 Evo"), (36, "Ford Mustang GT3"),
    (50, "Alpine A110 GT4"), (51, "Aston Martin Vantage GT4"), (52, "Audi R8 LMS GT4"), (53, "BMW M4 GT4"), (55, "Chevrolet Camaro GT4"), (56, "Ginetta G55 GT4"), (57, "KTM X-Bow GT4"), (58, "Maserati MC GT4"), (59, "McLaren 570S GT4"), (60, "Mercedes-AMG GT4"), (61, "Porsche 718 Cayman GT4"),
    (80, "Audi R8 LMS GT2"), (82, "KTM X-Bow GT2"), (83, "Maserati MC20 GT2"), (84, "Mercedes-AMG GT2"), (85, "Porsche 911 GT2 RS CS Evo"), (86, "Porsche 935"),
];

/// The cars of the other championships race at their own speed. Everything else is a GT3 car.
fn acc_class(model: i64) -> &'static str { match model { 9 | 28 => "Porsche Cup", 18 | 29 => "Super Trofeo", 26 => "Ferrari Challenge", 27 => "BMW M2 Cup", 50..=61 => "GT4", 80..=86 => "GT2", _ => "GT3" } }

/// The laps of each car in the order they were driven, with the place of the driver in the car's own list.
fn acc_laps(v: &Json, race: &BTreeMap<i64, (f64, usize)>) -> BTreeMap<i64, Vec<(usize, Lap)>> {
    let mut cars: BTreeMap<i64, Vec<(usize, f64, Lap)>> = BTreeMap::new();
    for l in list(&v["laps"]) {
        let Some(car) = number(l, "carId") else { continue };
        // the game's own files: marks for laps into and out of the pits, and the clock at the end of each lap
        let (time, end) = (number(l, "laptime").or(number(l, "lapTime")), number(l, "timestampMS"));
        let lap = Lap { n: 0, time: thousandths(time), valid: l["isValidForBest"].as_bool().unwrap_or(true) && number(l, "flags").unwrap_or(0.0) == 0.0, pit: false, end: end.map(|e| e / 1000.0) };
        cars.entry(car as i64).or_default().push((number(l, "driverIndex").or(number(l, "driverId")).unwrap_or(0.0).max(0.0) as usize, end.unwrap_or_default(), lap));
    }
    cars.into_iter().map(|(car, mut laps)| {
        laps.sort_by(|a, b| a.1.total_cmp(&b.1));
        // the server's files only know when the last lap ended; from there back every lap says when it began
        if let Some((total, count)) = race.get(&car).filter(|r| laps.iter().all(|l| l.2.end.is_none()) && r.0 > 0.0 && r.1 <= laps.len()) {
            let mut clock = Some(*total);
            for l in laps[..*count].iter_mut().rev() { l.2.end = clock; clock = clock.and_then(|c| Some(c - l.2.time?)); }
        }
        (car, laps.into_iter().enumerate().map(|(i, (d, _, l))| (d, Lap { n: i as u32 + 1, ..l })).collect())
    }).collect()
}

fn acc_results(file: &Path, t: &str) -> Result<Read, String> {
    // some files are UTF-16 without the mark that says so
    let t: String = if t.contains('\0') { t.replace('\0', "") } else { t.to_string() };
    let v = json(&t)?;
    let (result, kind) = if v["snapShot"].is_object() { (&v["snapShot"], text(&v["sessionDef"], "sessionType")) } else { (&v["sessionResult"], text(&v, "sessionType")) };
    if !result["leaderBoardLines"].is_array() { return Err("it holds no Assetto Corsa Competizione result".into()); }
    let what = match kind.trim_end_matches(|c: char| c.is_ascii_digit()).to_uppercase().as_str() { "R" => What::Race, "Q" => What::Qualifying, "FP" => What::Practice, _ => match kind.as_str() { "10" => What::Race, "4" => What::Qualifying, _ => What::Practice } };
    let track = [text(&v, "trackName"), text(&v["sessionDef"], "trackName")].into_iter().find(|t| !t.is_empty()).unwrap_or_default();
    let lines = list(&result["leaderBoardLines"]);
    let count = |l: &Json| number(&l["timing"], "lapCount").unwrap_or(0.0).clamp(0.0, 1e5) as u32;
    let number_of = |l: &Json| number(&l["car"], "carId").unwrap_or(-1.0) as i64;
    let model_of = |l: &Json| number(&l["car"], "carModel").unwrap_or(-1.0) as i64;
    let laps = acc_laps(&v, &lines.iter().map(|l| (number_of(l), (thousandths_of(number(&l["timing"], "totalTime")), count(l) as usize))).collect());
    // the server says which laps are valid, and who got a penalty
    let (judged, punished) = (list(&v["laps"]).iter().all(|l| l["isValidForBest"].is_boolean()), v["penalties"].is_array() && what == What::Race);
    let several = lines.iter().any(|l| acc_class(model_of(l)) != acc_class(model_of(&lines[0])));
    let wet = match &result["isWetSession"] { Json::Bool(b) => Some(*b), Json::Number(n) => n.as_f64().map(|n| n > 0.0), _ => None };
    let mut drivers = Vec::new();
    for (i, l) in lines.iter().enumerate() {
        let model = model_of(l);
        let car = ACC_CARS.iter().find(|c| c.0 == model).map_or_else(|| format!("Car {model}"), |c| c.1.to_string());
        let place = if several { lines[..i].iter().filter(|o| acc_class(model_of(o)) == acc_class(model)).count() } else { i } as u32 + 1;
        let (all, crew) = (laps.get(&number_of(l)), list(&l["car"]["drivers"]));
        for (n, d) in crew.iter().enumerate() {
            let name = format!("{} {}", text(d, "firstName"), text(d, "lastName")).trim().to_string();
            let account = text(d, "playerId");
            let id = if account.len() > 10 { account } else { name.clone() };
            if drivers.iter().any(|x: &Driver| x.id == id) { continue; }
            let own: Vec<Lap> = all.map_or(vec![], |a| a.iter().filter(|l| l.0 == n || crew.len() == 1).map(|l| l.1).collect());
            // of a car with several drivers each has their own laps, where the file lists them
            let shared = crew.len() > 1 && all.is_some();
            drivers.push(Driver {
                id, name, car: car.clone(), laps: if shared { own.len() as u32 } else { count(l) }, best: if shared { least(own.iter().filter(|l| l.valid).filter_map(|l| l.time)) } else { thousandths(number(&l["timing"], "bestLap")) }, place: Some(place), finished: true,
                class: if several { acc_class(model).into() } else { String::new() }, in_class: place != i as u32 + 1, valid: (judged && !own.is_empty()).then(|| own.iter().filter(|l| l.valid && l.time.is_some()).count() as u32),
                penalties: punished.then(|| list(&v["penalties"]).iter().filter(|p| number(p, "carId") == Some(number_of(l) as f64) && (crew.len() == 1 || number(p, "driverIndex") == Some(n as f64)) && !matches!(text(p, "penalty").as_str(), "" | "None")).count() as f64), list: own, ..Driver::default()
            });
        }
    }
    let mut s = Session { what, when: changed(file), track: nice(&track), field: Some(lines.len() as u32), drivers, wet, ..Session::default() };
    digest(&mut s);
    Ok(Read { sessions: vec![s], direct: vec![] })
}

// ---------------------------------------------------------------- rFactor and its relatives

/// What happened in one session, by the names of the drivers. Nothing where the game does not say it in a form that is known.
#[derive(Default)]
struct Log { contacts: Option<Vec<String>>, penalties: Option<Vec<String>>, warnings: Option<Vec<String>> }

/// The log of a session. It is no clean XML, because names and chat stand in it as they were typed.
fn rfactor_log(t: &str) -> Log {
    let whole = |s: &str| s.replace("&lt;", "<").replace("&gt;", ">").replace("&quot;", "\"").replace("&apos;", "'").replace("&amp;", "&").trim().to_string();
    let attribute = |a: &str, name: &str| a.split_once(&format!(" {name}=\"")).and_then(|(_, r)| r.split_once('"')).map(|(v, _)| whole(v));
    // the attributes and the text of each event of one kind
    let events = |tag: &str| { let (open, close) = (format!("<{tag} "), format!("</{tag}>")); t.split(&open).skip(1).filter_map(move |r| { let (all, _) = r.split_once(&close)?; let (a, text) = all.split_once('>')?; Some((format!(" {a}"), whole(text))) }).collect::<Vec<_>>() };
    if !t.contains("</") { return Log::default(); }
    // both cars report a contact, and a longer one is reported again and again: once in three seconds for each driver
    let mut last: BTreeMap<String, f64> = BTreeMap::new();
    let contacts = events("Incident").into_iter().filter_map(|(a, text)| {
        let who = attribute(&a, "Driver").or_else(|| { let (n, _) = text.split_once(") reported contact")?; n.rsplit_once('(').map(|(n, _)| n.trim().to_string()) })?;
        let et = attribute(&a, "et").and_then(|e| e.parse::<f64>().ok()).unwrap_or_default();
        last.insert(who.clone(), et).is_none_or(|l| (et - l).abs() > 3.0).then_some(who)
    }).collect();
    let mut known = true;
    let penalties: Vec<String> = events("Penalty").into_iter().filter_map(|(a, text)| {
        if let Some((n, _)) = text.split_once(" received ") { return Some(attribute(&a, "Driver").unwrap_or(n.trim().to_string())); }
        known &= [" served ", " before serving ", " cleared "].iter().any(|w| text.contains(w));
        None
    }).collect();
    let limits = events("TrackLimits");
    let warnings = (!limits.is_empty()).then(|| limits.into_iter().filter(|(a, _)| attribute(a, "WarningPoints").and_then(|p| p.parse::<f64>().ok()).is_some_and(|p| p > 0.0)).filter_map(|(a, _)| attribute(&a, "Driver")).collect());
    Log { contacts: Some(contacts), penalties: known.then_some(penalties), warnings }
}

fn rfactor(_: &Path, t: &str) -> Result<Read, String> {
    let start = t.find("<rFactorXML").ok_or("it holds no race result")?;
    let end = t.rfind("</rFactorXML>").ok_or("it is not complete")? + "</rFactorXML>".len();
    if end < start { return Err("it is damaged".into()); }
    // the log of each session is read by itself, because the game does not write it cleanly; its number stands in its place
    let mut clean = String::with_capacity(end - start);
    let mut rest = &t[start..end];
    let mut logs: Vec<Log> = Vec::new();
    while let Some(a) = rest.find("<Stream>") {
        clean.push_str(&rest[..a]);
        rest = rest[a..].find("</Stream>").map_or("", |b| { logs.push(rfactor_log(&rest[a + "<Stream>".len()..a + b])); clean.push_str(&format!("<Stream n=\"{}\"/>", logs.len() - 1)); &rest[a + b + "</Stream>".len()..] });
    }
    clean.push_str(rest);
    let clean = whole_entities(&clean);
    let doc = roxmltree::Document::parse(&clean).map_err(|_| "it is damaged")?;
    let of = |n: roxmltree::Node, tag: &str| n.children().find(|c| c.has_tag_name(tag)).and_then(|c| c.text()).unwrap_or_default().trim().to_string();
    let mut out = Read::default();
    for r in doc.root_element().children().filter(|n| n.has_tag_name("RaceResults")) {
        let track = [of(r, "TrackCourse"), of(r, "TrackVenue")].into_iter().find(|t| !t.is_empty()).unwrap_or_default();
        let length = of(r, "TrackLength").parse::<f64>().ok().filter(|l| *l > 50.0 && *l < 500_000.0).map(|m| m / 1000.0);
        for s in r.children().filter(|n| n.is_element()) {
            let tag = s.tag_name().name();
            let what = match tag.trim_end_matches(|c: char| c.is_ascii_digit()) { "Race" => What::Race, "Qualify" => What::Qualifying, "TestDay" | "Practice" | "Warmup" => What::Practice, _ => continue };
            let when = [of(s, "DateTime"), of(r, "DateTime")].iter().find_map(|t| t.parse::<i64>().ok()).filter(|t| *t > 0);
            let log = s.children().find(|c| c.has_tag_name("Stream")).and_then(|c| logs.get(c.attribute("n")?.parse::<usize>().ok()?)).filter(|_| what == What::Race);
            let names: Vec<String> = s.children().filter(|n| n.has_tag_name("Driver")).map(|d| of(d, "Name")).collect();
            // two people of one name cannot be told apart in the log
            let once = names.iter().collect::<HashSet<_>>().len() == names.len();
            let times = |list: Option<&Vec<String>>, name: &str| list.filter(|_| once).map(|l| l.iter().filter(|n| *n == name).count() as f64);
            let drivers: Vec<Driver> = s.children().filter(|n| n.has_tag_name("Driver")).map(|d| {
                let name = of(d, "Name");
                let place = |tag: &str| of(d, tag).parse::<u32>().ok().filter(|p| *p > 0);
                let lap = |t: &str| t.trim().parse::<f64>().ok().filter(|t| *t > 0.0 && *t < 3600.0);
                let best = lap(&of(d, "BestLapTime")).or_else(|| least(d.children().filter(|n| n.has_tag_name("Lap")).filter_map(|n| lap(n.text()?))));
                // "et" is the clock at the beginning of a lap, so the next lap says when this one ended
                let laps: Vec<roxmltree::Node> = if what == What::Race { d.children().filter(|n| n.has_tag_name("Lap")).collect() } else { vec![] };
                let value = |n: &roxmltree::Node, a: &str| n.attribute(a).and_then(|v| v.trim().parse::<f64>().ok()).filter(|v| *v >= 0.0);
                let list = laps.iter().enumerate().map(|(i, n)| { let time = lap(n.text().unwrap_or_default()); let end = laps.get(i + 1).and_then(|m| value(m, "et")).or_else(|| Some(value(n, "et")? + time?)); Lap { n: value(n, "num").map_or(i as u32 + 1, |v| v as u32), time, valid: true, pit: n.attribute("pit") == Some("1"), end } }).collect();
                Driver { list, contacts: times(log.and_then(|l| l.contacts.as_ref()), &name), penalties: times(log.and_then(|l| l.penalties.as_ref()), &name), warnings: times(log.and_then(|l| l.warnings.as_ref()), &name), id: name.clone(), name, human: of(d, "isPlayer") == "1", car: of(d, "CarType"), class: of(d, "CarClass"), in_class: place("ClassPosition").is_some_and(|c| Some(c) != place("Position")), laps: of(d, "Laps").parse().unwrap_or(0), best, place: place("ClassPosition").or(place("Position")), grid: place("ClassGridPos").or(place("GridPos")), finished: of(d, "FinishStatus").to_lowercase().starts_with("finished"), ..Driver::default() }
            }).collect();
            if drivers.is_empty() { continue; }
            // "isPlayer" marks every person in the race, not only the one at this PC
            let people: Vec<&Driver> = drivers.iter().filter(|d| d.human).collect();
            let file = of(r, "PlayerFile");
            let me = if let [one] = people[..] { Some(one.id.clone()) } else { people.iter().find(|d| d.name == file).map(|d| d.id.clone()) };
            let mut session = Session { id: when.map(|w| format!("{tag} {w} {track}")).unwrap_or_default(), what, when, track: track.clone(), length, drivers, me, ..Session::default() };
            digest(&mut session);
            out.sessions.push(session);
        }
    }
    Ok(out)
}

/// The games write names as they are, so a lone "&" has to become a proper one, and signs XML does not know have to go.
fn whole_entities(t: &str) -> String {
    let mut out = String::with_capacity(t.len());
    for (i, c) in t.char_indices() {
        match c {
            '&' => { let rest = &t[i + 1..]; let known = ["amp;", "lt;", "gt;", "quot;", "apos;"].iter().any(|e| rest.starts_with(e)); out.push_str(if known { "&" } else { "&amp;" }); }
            c if (c as u32) < 32 && !matches!(c, '\n' | '\r' | '\t') || matches!(c, '\u{fffe}' | '\u{ffff}') => {}
            c => out.push(c),
        }
    }
    out
}

// ---------------------------------------------------------------- iRacing

/// The person who downloaded a list that does not say whose it is.
const OWNER: &str = "me";

fn iracing(_: &Path, t: &str) -> Result<Read, String> {
    if t.trim_start_matches('\u{feff}').trim_start().starts_with(['{', '[']) { iracing_json(&json(t)?) } else { iracing_csv(t) }
}

fn iracing_what(name: &str) -> What { let n = name.to_lowercase(); if n.contains("race") { What::Race } else if n.contains("qual") { What::Qualifying } else { What::Practice } }

fn iracing_track(t: &Json) -> String { let (a, b) = (text(t, "track_name"), text(t, "config_name")); if b.is_empty() || b == "N/A" { a } else { format!("{a} {b}") } }

/// The rating of one licence category, as the statistic of the game list or, for the old "Road", under its own name.
fn iracing_after(category: &str, rating: Option<f64>, safety: Option<f64>) -> Vec<(String, f64)> {
    let id = category.to_lowercase().replace(' ', "-");
    if id.is_empty() { return vec![]; }
    let named = |stat: &str, name: &str| if id == "road" { format!("{name} Road") } else { format!("{stat}-{id}") };
    let (r, s) = (rating.filter(|r| *r > 0.0).map(|r| (named("irating", "iRating"), r)), safety.filter(|s| *s > 0.0 && *s < 1000.0).map(|s| (named("safety", "Safety Rating"), s / 100.0)));
    r.into_iter().chain(s).collect()
}

/// No race has more places, laps or incidents. Whatever is larger comes from a damaged file.
fn sane(n: &f64) -> bool { (0.0..1e5).contains(n) }

fn iracing_json(v: &Json) -> Result<Read, String> {
    let v = if v["data"]["session_results"].is_array() { &v["data"] } else { v };
    let mut out = Read::default();
    let place = |r: &Json, key: &str| number(r, key).filter(sane).map(|p| p as u32 + 1);
    // in a race with several classes the place in the own one is what counts
    let apart = |r: &Json| place(r, "finish_position_in_class").is_some_and(|c| Some(c) != place(r, "finish_position"));
    let laps = |r: &Json| number(r, "laps_complete").unwrap_or(0.0).clamp(0.0, 1e5) as u32;
    let lap = |r: &Json, key: &str| number(r, key).filter(|t| *t > 0.0 && *t < 36_000_000.0).map(|t| t / 10_000.0);
    let bad = |r: &Json| number(r, "incidents").filter(sane);
    if v["session_results"].is_array() {
        let (id, when) = (text(v, "subsession_id"), clock::read(&text(v, "start_time")));
        // an event can have several races. The last one is the one that counts in lists; heats and the like get their own number
        let all = list(&v["session_results"]);
        let named = |s: &Json| iracing_what(&format!("{} {}", text(s, "simsession_type_name"), text(s, "simsession_name")));
        let turn = |i: usize| number(&all[i], "simsession_number").unwrap_or(i as f64);
        for (n, s) in all.iter().enumerate() {
            let results: Vec<&Json> = list(&s["results"]).iter().flat_map(|r| if r["driver_results"].is_array() { list(&r["driver_results"]).iter().collect() } else { vec![r] }).collect();
            let what = named(s);
            let main = (0..all.len()).filter(|i| named(&all[*i]) == what).max_by(|a, b| turn(*a).total_cmp(&turn(*b)).then(a.cmp(b))) == Some(n);
            let drivers = results.iter().filter(|r| number(r, "cust_id").is_some_and(|c| c > 0.0)).map(|r| Driver {
                id: text(r, "cust_id"), name: text(r, "display_name"), car: text(r, "car_name"), laps: laps(r), best: lap(r, "best_lap_time"), average: lap(r, "average_lap"), rating: number(r, "oldi_rating").filter(|r| *r > 0.0 && sane(r)),
                class: text(r, "car_class_id"), in_class: apart(r), place: place(r, "finish_position_in_class").or(place(r, "finish_position")), grid: place(r, "starting_position_in_class").or(place(r, "starting_position")), finished: true, laps_led: number(r, "laps_lead").filter(sane).map(|n| n as u32), incidents: bad(r),
                after: if what == What::Race { iracing_after(&text(v, "license_category"), number(r, "newi_rating").filter(sane), number(r, "new_sub_level")) } else { vec![] }, human: r["ai"].as_bool() != Some(true), ..Driver::default()
            }).collect();
            out.sessions.push(Session { id: if main { format!("{id}/{what:?}") } else { format!("{id}/{what:?}/{n}") }, what, when, track: iracing_track(&v["track"]), discipline: text(v, "license_category"), drivers, ..Session::default() });
        }
        return Ok(out);
    }
    // the archive: rows somewhere inside lists of lists, all of them the owner's
    fn rows<'a>(v: &'a Json, deep: u8, out: &mut Vec<&'a Json>) {
        match v { Json::Array(a) if deep < 6 => a.iter().for_each(|x| rows(x, deep + 1, out)), Json::Object(o) if o.contains_key("subsession_id") => out.push(v), Json::Object(o) if deep < 6 => o.values().for_each(|x| rows(x, deep + 1, out)), _ => {} }
    }
    let mut found = Vec::new();
    rows(v, 0, &mut found);
    if found.is_empty() { return Err("it holds no iRacing results".into()); }
    for r in found {
        let what = iracing_what(&text(r, "event_type_name"));
        let id = Some(text(r, "cust_id")).filter(|c| !c.is_empty()).unwrap_or(OWNER.into());
        let name = [text(r, "display_name"), "You (downloaded list)".into()].into_iter().find(|n| !n.is_empty()).unwrap_or_default();
        let d = Driver { id: id.clone(), name, human: true, car: text(r, "car_name"), in_class: apart(r), laps: laps(r), place: place(r, "finish_position_in_class").or(place(r, "finish_position")), grid: place(r, "starting_position_in_class").or(place(r, "starting_position")), finished: true, laps_led: number(r, "laps_led").filter(sane).map(|n| n as u32), incidents: bad(r), ..Driver::default() };
        out.sessions.push(Session { id: format!("{}/{what:?}", text(r, "subsession_id")), what, when: clock::read(&text(r, "start_time")), track: iracing_track(&r["track"]), field: number(r, "num_drivers").map(|n| n.max(0.0) as u32).or(Some(2)), strength: number(r, "event_strength_of_field").filter(|s| *s > 0.0 && sane(s)), discipline: text(r, "license_category"), drivers: vec![d], me: Some(id), ..Session::default() });
    }
    Ok(out)
}

fn iracing_csv(t: &str) -> Result<Read, String> {
    let table = super::table::csv(t);
    let at = |head: &[String], names: &[&str]| names.iter().find_map(|n| head.iter().position(|h| plain(h) == *n));
    let cell = |row: &[String], i: Option<usize>| i.and_then(|i| row.get(i)).map(|s| s.trim().to_string()).unwrap_or_default();
    let count = |s: &str| s.replace(',', "").parse().ok().filter(sane).map(|n| n as u32);
    let place = |s: &str| count(s).filter(|p| *p > 0);
    let time = |s: &str| crate::model::value::parse(Kind::Lap, s, "", &[]).filter(|p| p.exact && !s.starts_with('-')).and_then(|p| p.value.number()).filter(|v| *v > 0.0);
    // one race: a small table about the event, then one with a line per driver
    if let Some(n) = table.iter().position(|r| at(r, &["finpos"]).is_some() && at(r, &["name"]).is_some()) {
        let (about, head) = (&table[..n], &table[n]);
        let info = |name: &str| about.first().and_then(|h| at(h, &[name])).and_then(|i| about.get(1)?.get(i)).cloned().unwrap_or_default();
        let col = |names: &[&str]| at(head, names);
        let (fin, id, name, car, grid, led, best, laps, inc, ir, average, before) = (col(&["finpos"]), col(&["custid"]), col(&["name"]), col(&["car"]), col(&["startpos"]), col(&["lapsled"]), col(&["fastestlaptime"]), col(&["lapscomp"]), col(&["inc"]), col(&["newirating"]), col(&["averagelaptime"]), col(&["oldirating"]));
        let drivers: Vec<Driver> = table[n + 1..].iter().filter(|r| r.len() > 3 && !cell(r, id).starts_with('-')).map(|r| Driver {
            id: [cell(r, id), cell(r, name)].into_iter().find(|x| !x.is_empty()).unwrap_or_default(), name: cell(r, name), car: cell(r, car), laps: count(&cell(r, laps)).unwrap_or(0), best: time(&cell(r, best)), place: place(&cell(r, fin)), grid: place(&cell(r, grid)), finished: true, average: time(&cell(r, average)), rating: count(&cell(r, before)).filter(|r| *r > 0).map(f64::from),
            laps_led: count(&cell(r, led)), incidents: count(&cell(r, inc)).map(f64::from), after: count(&cell(r, ir)).filter(|r| *r > 0).map(|r| vec![("iRating (from a race file)".to_string(), f64::from(r))]).unwrap_or_default(), human: true, ..Driver::default()
        }).collect();
        if drivers.is_empty() { return Err("it holds no iRacing results".into()); }
        return Ok(Read { sessions: vec![Session { id: String::new(), what: What::Race, when: clock::read(&info("starttime")), track: info("track"), drivers, ..Session::default() }], direct: vec![] });
    }
    let head = table.first().ok_or("it is empty")?;
    let col = |names: &[&str]| at(head, names);
    let (id, fin) = (col(&["subsessionid"]), col(&["finishposition", "finishpos"]));
    let (own_fin, own_grid) = (col(&["finishpositioninclass", "finishposinclass"]), col(&["startingpositioninclass", "startposinclass"]));
    if id.is_none() || fin.is_none() { return Err("it holds no iRacing results".into()); }
    let (when, what, track, config, grid, laps, led, inc, car, field, strong, kind_of) = (col(&["starttime"]), col(&["eventtypename", "eventtype"]), col(&["trackname", "track"]), col(&["trackconfig"]), col(&["startposition", "startpos"]), col(&["lapscompleted", "lapscomplete"]), col(&["lapsled"]), col(&["incidents"]), col(&["carname", "car"]), col(&["numdrivers"]), col(&["eventstrengthoffield", "strengthoffield", "sof"]), col(&["licensecategory"]));
    let sessions = table[1..].iter().filter(|r| !cell(r, id).is_empty()).map(|r| {
        let kind = iracing_what(&if what.is_some() { cell(r, what) } else { "Race".into() });
        let d = Driver { id: OWNER.into(), name: "You (downloaded list)".into(), human: true, car: cell(r, car), laps: count(&cell(r, laps)).unwrap_or(0), in_class: place(&cell(r, own_fin)).is_some_and(|c| Some(c) != place(&cell(r, fin))), place: place(&cell(r, own_fin)).or(place(&cell(r, fin))), grid: place(&cell(r, own_grid)).or(place(&cell(r, grid))), finished: true, laps_led: count(&cell(r, led)), incidents: count(&cell(r, inc)).map(f64::from), ..Driver::default() };
        Session { id: format!("{}/{kind:?}", cell(r, id)), what: kind, when: clock::read(&cell(r, when)), track: iracing_track(&serde_json::json!({ "track_name": cell(r, track), "config_name": cell(r, config) })), field: count(&cell(r, field)).or(Some(2)), strength: count(&cell(r, strong)).filter(|s| *s > 0).map(f64::from), discipline: cell(r, kind_of), drivers: vec![d], me: Some(OWNER.into()), ..Session::default() }
    }).collect();
    Ok(Read { sessions, direct: vec![] })
}

// ---------------------------------------------------------------- Steam

/// Steam's own settings file on this PC: how many minutes each game was open.
fn steam(file: &Path, t: &str, game: &Game) -> Result<Read, String> {
    let Some(app) = game.steam.map(|a| a.to_string()) else { return Ok(Read::default()) };
    let all = folders::vdf(t);
    let minutes = all.iter().find(|(p, _)| p.len() > 2 && p[p.len() - 1] == "playtime" && p[p.len() - 2] == app && p[p.len() - 3] == "apps").and_then(|(_, v)| v.parse::<f64>().ok()).filter(|m| *m > 0.0);
    let Some(minutes) = minutes else { return Ok(Read::default()) };
    let id = file.ancestors().nth(2).and_then(|p| p.file_name()).unwrap_or_default().to_string_lossy().into_owned();
    let name = all.iter().find(|(p, _)| p.last().is_some_and(|k| k == "personaname")).map_or_else(|| format!("Steam account {id}"), |(_, v)| v.clone());
    let f = super::known(game, "playtime", Value::Number(minutes * 60.0), "Counted by Steam on this PC");
    Ok(Read { sessions: vec![], direct: f.map(|f| (Person { id, name, sessions: 0, me: false }, f)).into_iter().collect() })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::games::registry;

    fn game(id: &str) -> &'static Game { registry().game(id).unwrap() }
    fn n(f: &[Finding], id: &str) -> Option<f64> { f.iter().find(|x| x.stat.as_deref() == Some(id)).and_then(|x| x.value.as_ref()?.number()) }
    fn all(r: Read, g: &str, who: &str) -> Vec<Finding> { Scan { sessions: r.sessions, direct: r.direct, ..Scan::default() }.findings(game(g), &[who.into()]).0 }

    #[test]
    fn every_reader_named_in_the_game_list_exists() {
        for g in &registry().games { for f in &g.files { assert!(reader(f).is_some(), "{}: {f}", g.id); } }
        // a console never gets a scanner
        assert!(readers_for(game("assetto-corsa"), "PlayStation").is_empty());
        assert_eq!(readers_for(game("assetto-corsa"), "PC").iter().map(|r| r.id).collect::<Vec<_>>(), ["ac-results", "ac-bests", "steam-local"]);
        assert!(readers_for(game("gran-turismo-7"), "PlayStation").is_empty());
    }

    const AC: &str = r#"{"track":"ks_silverstone","players":[{"name":"Alex Rivera","car":"ferrari_458"},{"name":"Petr Lukas","car":"mercedes_sls_gt3"},{"name":"Oscar Dahl","car":"mclaren_mp412c_gt3"}],
      "sessions":[{"name":"Quick Race","type":3,"laps":[{"lap":0,"car":0,"time":189611},{"lap":1,"car":0,"time":142926},{"lap":1,"car":0,"time":-1},{"lap":1,"car":1,"time":144000},{"lap":1,"car":2,"time":142500}],
      "lapstotal":[2,2,2],"bestLaps":[{"car":0,"time":4344271,"lap":1}],"raceResult":[2,0,1]},{"name":"Qualify","type":2,"laps":[],"lapstotal":[0,0,0]}]}"#;

    #[test]
    fn assetto_corsa() {
        let r = ac_results(Path::new("x.json"), AC).unwrap();
        assert_eq!((r.sessions[0].me.as_deref(), r.sessions[0].drivers[1].car.as_str(), r.sessions[0].drivers[0].best), (Some("Alex Rivera"), "Mercedes SLS GT3", Some(142.926)));
        let f = all(r, "assetto-corsa", "Alex Rivera");
        assert_eq!(["races", "wins", "podiums", "fastest-laps", "laps"].map(|i| n(&f, i)), [Some(1.0), Some(0.0), Some(1.0), Some(0.0), Some(2.0)]);
        let r = ac_bests(Path::new("personalbest.ini"), "[FERRARI_458@SILVERSTONE]\r\nDATE=1456939641000\r\nTIME=142029\r\n\r\n[KS_MAZDA_MX5_CUP@KS_NURBURGRING-LAYOUT_SPRINT_A]\r\nDATE=0\r\nTIME=0\r\n").unwrap();
        assert_eq!((r.direct.len(), r.direct[0].1.label.as_str(), r.direct[0].1.value.clone()), (1, "Silverstone, Ferrari 458", Some(Value::Number(142.029))));
        for bad in ["", "{}", "{\"players\":[],\"sessions\":[]}", "[1,2"] { assert!(ac_results(Path::new("x"), bad).is_err()); }
    }

    #[test]
    fn assetto_corsa_competizione_in_both_forms() {
        let line = |name: &str, id: &str, car: u8, laps: u8, best: u32| format!(r#"{{"car":{{"raceNumber":82,"carModel":{car},"drivers":[{{"firstName":"{name}","lastName":"Quinn","playerId":"{id}"}}]}},"timing":{{"bestLap":{best},"lapCount":{laps},"totalTime":2329129}}}}"#);
        let lines = [line("Lara", "S76561190000000001", 32, 23, 90837), line("Bo", "0", 1, 23, 99999)].join(",");
        let server = format!(r#"{{"sessionType":"R","trackName":"brands_hatch","sessionResult":{{"leaderBoardLines":[{lines}]}},"laps":[]}}"#);
        let client = format!(r#"{{"sessionDef":{{"sessionType":10}},"snapShot":{{"leaderBoardLines":[{lines}]}}}}"#);
        for t in [server.clone(), client, server.chars().flat_map(|c| [c, '\0']).collect()] {
            let r = acc_results(Path::new("a.json"), &t).unwrap();
            let s = &r.sessions[0];
            assert_eq!((s.what, s.drivers[0].id.as_str(), s.drivers[0].car.as_str(), s.drivers[1].id.as_str(), s.drivers[1].best), (What::Race, "S76561190000000001", "Ferrari 296 GT3", "Bo Quinn", None));
            assert_eq!(n(&all(r, "assetto-corsa-competizione", "S76561190000000001"), "wins"), Some(1.0));
        }
        assert!(acc_results(Path::new("a"), "{\"x\":1}").is_err());
    }

    const RF: &str = r#"<?xml version="1.0" encoding="utf-8"?><!DOCTYPE rF [<!ENTITY rFEnt "rFactor Entity">]><rFactorXML version="1.0"><RaceResults><PlayerFile>Alan Reyes</PlayerFile><DateTime>1456939641</DateTime><TrackVenue>Taruma</TrackVenue><TrackCourse>Taruma</TrackCourse><TrackLength>3000</TrackLength>
      <Race><DateTime>1456941184</DateTime><Stream><ChatMessage et="3">a <b & c</ChatMessage></Stream>
      <Driver><Name>Alan Reyes</Name><CarType>F309</CarType><TeamName>Smith & Sons</TeamName><isPlayer>1</isPlayer><GridPos>1</GridPos><Position>1</Position><Lap num="1">--.----</Lap><Lap num="2">60.0645</Lap><BestLapTime>57.6839</BestLapTime><Laps>20</Laps><FinishStatus>Finished Normally</FinishStatus></Driver>
      <Driver><Name>Kim &amp; Co</Name><CarType>F309</CarType><isPlayer>1</isPlayer><GridPos>2</GridPos><Position>2</Position><Lap num="1">59.5</Lap><Laps>18</Laps><FinishStatus>DNF</FinishStatus></Driver>
      <Driver><Name>Computer</Name><isPlayer>0</isPlayer><Position>3</Position><Laps>18</Laps><FinishStatus>None</FinishStatus></Driver></Race>
      <Qualify><Driver><Name>Alan Reyes</Name><isPlayer>1</isPlayer><Position>1</Position><Laps>5</Laps></Driver></Qualify></RaceResults></rFactorXML> stray"#;

    #[test]
    fn rfactor_and_its_relatives() {
        let r = rfactor(Path::new("r.xml"), RF).unwrap();
        assert_eq!((r.sessions.len(), r.sessions[0].me.as_deref(), r.sessions[0].drivers[1].name.as_str(), r.sessions[0].drivers[1].best), (2, Some("Alan Reyes"), "Kim & Co", Some(59.5)));
        let people = crate::import::races::people(&r.sessions);
        assert_eq!((people.len(), people[0].me, people[1].me), (2, true, false));
        // the same file twice counts once
        let mut twice = rfactor(Path::new("r.xml"), RF).unwrap();
        twice.sessions.extend(r.sessions);
        let f = all(twice, "rfactor-2", "Alan Reyes");
        assert_eq!(["races", "wins", "poles", "fastest-laps", "laps", "distance"].map(|i| n(&f, i)), [Some(1.0), Some(1.0), Some(1.0), Some(1.0), Some(25.0), Some(75.0)]);
        for bad in ["", "<rFactorXML>", "<rFactorXML><RaceResults><Race></RaceResults></rFactorXML>", "</rFactorXML><rFactorXML"] { assert!(rfactor(Path::new("r"), bad).is_err(), "{bad}"); }
    }

    #[test]
    fn places_count_within_the_class_of_the_car() {
        let driver = |name: &str, class: &str, place: u8, own: u8, best: &str| format!("<Driver><Name>{name}</Name><CarType>{class} car</CarType><CarClass>{class}</CarClass><isPlayer>1</isPlayer><GridPos>{place}</GridPos><Position>{place}</Position><ClassGridPos>{own}</ClassGridPos><ClassPosition>{own}</ClassPosition><BestLapTime>{best}</BestLapTime><Laps>20</Laps><FinishStatus>Finished Normally</FinishStatus></Driver>");
        let t = format!("<rFactorXML><RaceResults><TrackCourse>Le Mans</TrackCourse><Race><DateTime>1456941184</DateTime>{}{}{}</Race></RaceResults></rFactorXML>", driver("A", "Hypercar", 1, 1, "210.5"), driver("Lily", "GT3", 18, 1, "240.1"), driver("C", "GT3", 19, 2, "241"));
        let r = rfactor(Path::new("r.xml"), &t).unwrap();
        let (f, notes) = Scan { sessions: r.sessions, ..Scan::default() }.findings(game("le-mans-ultimate"), &["Lily".into()]);
        assert_eq!(["races", "wins", "podiums", "poles", "fastest-laps"].map(|i| n(&f, i)), [Some(1.0); 5]);
        assert!(notes.iter().any(|n| n.contains("in your class")), "{notes:?}");
    }

    #[test]
    fn every_race_of_an_event_counts() {
        let part = |n: i8, kind: &str, name: &str, laps: u8, place: u8| format!(r#"{{"simsession_number":{n},"simsession_type_name":"{kind}","simsession_name":"{name}","results":[{{"cust_id":1,"display_name":"Lily","finish_position":{place},"laps_complete":{laps}}},{{"cust_id":2,"display_name":"Bo","finish_position":5,"laps_complete":{laps}}}]}}"#);
        let t = format!(r#"{{"subsession_id":7,"start_time":"2026-01-08T19:00:12Z","track":{{"track_name":"Knoxville"}},"session_results":[{}]}}"#, [part(-3, "Open Practice", "PRACTICE", 12, 0), part(-2, "Practice", "WARMUP", 4, 1), part(-1, "Race", "HEAT 1", 10, 0), part(0, "Race", "FEATURE", 40, 0)].join(","));
        let list = "Subsession ID,Start Time,Event Type Name,Num Drivers,Track Name,Start Position,Finish Position,Laps Completed\n7,2026-01-08T19:00:12Z,Race,2,Knoxville,1,1,40\n";
        let mut r = iracing(Path::new("a.json"), &t).unwrap();
        let me = |s: &mut Session| for d in &mut s.drivers { if d.id == OWNER { d.id = "1".into(); } };
        r.sessions.extend(iracing(Path::new("b.csv"), list).unwrap().sessions.into_iter().map(|mut s| { me(&mut s); s }));
        // the feature race is also in the downloaded list, and counts once
        assert_eq!(["races", "wins", "laps"].map(|i| n(&all(Read { sessions: r.sessions.clone(), direct: vec![] }, "iracing", "1"), i)), [Some(2.0), Some(2.0), Some(66.0)]);
    }

    #[test]
    fn best_laps_of_different_cars_stay_apart() {
        let long = "Circuit de Spa-Francorchamps Grand Prix Pits";
        let labels: Vec<String> = [("Dallara F3", 125.0), ("Mazda MX-5 Cup 2016 Global", 165.0)].map(|(c, t)| record(long, c, t, None).label).into();
        assert!(labels[0].ends_with(", Dallara F3") && labels[1].contains(", Mazda MX-5") && labels.iter().all(|l| l.chars().count() <= 40), "{labels:?}");
        let mut list = vec![record(long, "Dallara F3", 125.0, None)];
        for t in [126.0, 124.5] { super::super::races::keep_best(&mut list, record(long, "Dallara F3", t, None)); }
        assert_eq!((list.len(), list[0].value.clone()), (1, Some(Value::Number(124.5))));
    }

    #[test]
    fn iracing_downloads() {
        let race = r#"{"subsession_id":90000001,"license_category":"Sports Car","start_time":"2021-01-08T19:00:12Z","track":{"track_name":"Bathurst","config_name":"N/A"},
          "session_results":[{"simsession_type_name":"Race","results":[{"cust_id":90010,"display_name":"Alex Rivera","finish_position":0,"laps_lead":5,"laps_complete":5,"best_lap_time":1296209,"starting_position":1,"newi_rating":3296,"new_sub_level":370,"incidents":4},{"cust_id":90011,"display_name":"Bo Lind","finish_position":1,"laps_complete":5,"best_lap_time":1290000,"starting_position":0}]}]}"#;
        let archive = r#"[[{"subsession_id":90000001,"cust_id":90010,"start_time":"2021-01-08T19:00:12Z","event_type_name":"Race","num_drivers":2,"car_name":"BMW M8 GTE","starting_position":1,"finish_position":0,"laps_complete":5,"laps_led":5,"incidents":4,"track":{"track_name":"Bathurst"}}],
          [{"subsession_id":90000009,"cust_id":90010,"start_time":"2021-02-08T19:00:12Z","event_type_name":"Race","num_drivers":30,"car_name":"BMW M8 GTE","starting_position":7,"finish_position":4,"laps_complete":20,"laps_led":0,"incidents":2,"track":{"track_name":"Spa"}}]]"#;
        let mut r = iracing(Path::new("a.json"), race).unwrap();
        r.sessions.extend(iracing(Path::new("b.json"), archive).unwrap().sessions);
        let f = all(r, "iracing", "90010");
        // the race that is in both files counts once
        assert_eq!(["races", "wins", "podiums", "poles", "laps", "laps-led", "incidents", "average-finish", "average-start", "irating-sports-car", "safety-sports-car"].map(|i| n(&f, i)), [Some(2.0), Some(1.0), Some(1.0), Some(0.0), Some(25.0), Some(5.0), Some(6.0), Some(3.0), Some(5.0), Some(3296.0), Some(3.7)]);
        let one = "\"Start Time\",\"Track\",\"Series\"\n\"2019.09.10 5:40 PM GMT\",\"Suzuka\",\"Hosted\"\n\n\"Fin Pos\",\"Car\",\"Cust ID\",\"Name\",\"Start Pos\",\"Laps Led\",\"Fastest Lap Time\",\"Laps Comp\",\"Inc\"\n\"1\",\"BMW M8 GTE\",\"90010\",\"Alex Rivera\",\"2\",\"1\",\"1:54.350\",\"29\",\"6\"\n\"2\",\"BMW M8 GTE\",\"90011\",\"Erik Lind\",\"18\",\"0\",\"\",\"3\",\"3\"\n\"1\",\"BMW\",\"-5\",\"Team\",\"1\",\"0\",\"\",\"3\",\"3\"\n";
        let r = iracing(Path::new("e.csv"), one).unwrap();
        assert_eq!((r.sessions[0].drivers.len(), r.sessions[0].when, r.sessions[0].drivers[0].best), (2, Some(1_568_137_200), Some(114.35)));
        assert_eq!(n(&all(r, "iracing", "90010"), "wins"), Some(1.0));
        let list = "\u{feff}Subsession ID,Start Time,Event Type Name,Num Drivers,Track Name,Start Position,Finish Position,Laps Completed,Incidents,Car Name\n1,2024-05-01T10:00:00Z,Race,20,Spa,3,1,12,0,Porsche\n2,2024-05-02T10:00:00Z,Practice,20,Spa,0,0,12,0,Porsche\n";
        let f = all(iracing(Path::new("s.csv"), list).unwrap(), "iracing", OWNER);
        assert_eq!(["races", "wins", "laps"].map(|i| n(&f, i)), [Some(1.0), Some(1.0), Some(24.0)]);
        for bad in ["", "a,b\n1,2", "{}", "[1]"] { assert!(iracing(Path::new("x"), bad).is_err(), "{bad}"); }
    }

    #[test]
    fn absurd_numbers_in_a_result_are_left_out() {
        let race = r#"{"subsession_id":1,"license_category":"Sports Car","start_time":"2021-01-08T19:00:12Z","track":{"track_name":"Spa"},"session_results":[{"simsession_type_name":"Race","results":[
          {"cust_id":10,"display_name":"Alex Rivera","finish_position":4294967295,"starting_position":1e300,"laps_complete":5,"laps_lead":1e300,"incidents":1e20,"new_sub_level":18446744073709551615},{"cust_id":11,"display_name":"Bo Lind","finish_position":1,"laps_complete":5}]}]}"#;
        let r = iracing(Path::new("a.json"), race).unwrap();
        assert_eq!((r.sessions[0].drivers[0].place, r.sessions[0].drivers[0].grid), (None, None));
        let f = all(r, "iracing", "10");
        assert_eq!(["incidents", "laps-led", "safety-sports-car", "average-finish"].map(|i| n(&f, i)), [None; 4]);
        let list = "Subsession ID,Start Time,Event Type Name,Num Drivers,Track Name,Start Position,Finish Position,Laps Completed,Laps Led,Incidents\n1,2024-05-01T10:00:00Z,Race,4294967295,Spa,3,1,4294967295,4294967295,4294967295\n2,2024-05-02T10:00:00Z,Race,20,Spa,3,4294967295,4294967295,4294967295,2\n";
        let f = all(iracing(Path::new("s.csv"), list).unwrap(), "iracing", OWNER);
        assert_eq!(["laps", "laps-led"].map(|i| n(&f, i).filter(|n| *n > 1e6)), [None; 2]);
    }

    #[test]
    fn steam_counts_minutes() {
        let t = "\"UserLocalConfigStore\" { \"friends\" { \"PersonaName\" \"Lily\" } \"Software\" { \"Valve\" { \"Steam\" { \"apps\" { \"244210\" { \"Playtime2wks\" \"5\" \"Playtime\" \"612\" } \"7\" { \"Playtime\" \"0\" } } } } } }";
        let r = steam(Path::new("C:/Steam/userdata/123/config/localconfig.vdf"), t, game("assetto-corsa")).unwrap();
        assert_eq!((r.direct[0].0.id.as_str(), r.direct[0].0.name.as_str(), r.direct[0].1.value.clone()), ("123", "Lily", Some(Value::Number(36_720.0))));
        assert!(steam(Path::new("x"), t, game("rfactor-2")).unwrap().direct.is_empty());
    }

    #[test]
    fn a_folder_with_other_things_in_it_is_no_problem() {
        let d = std::env::temp_dir().join(format!("statracers-scan-{}", std::process::id()));
        fs::create_dir_all(d.join("Sessions/deeper")).unwrap();
        fs::write(d.join("race_out.json"), AC).unwrap();
        fs::write(d.join("Sessions/copy.json"), AC).unwrap();
        fs::write(d.join("Sessions/deeper/not looked at.json"), AC).unwrap();
        fs::write(d.join("broken.json"), "{").unwrap();
        fs::write(d.join("notes.txt"), "hello").unwrap();
        let before: Vec<u64> = ["race_out.json", "broken.json"].map(|f| storage::print(&d.join(f)).unwrap()).to_vec();
        let s = scan(reader("ac-results").unwrap(), game("assetto-corsa"), std::slice::from_ref(&d));
        assert_eq!((s.read, s.refused.len(), s.people[0].name.as_str(), s.people[0].me), (2, 1, "Alex Rivera", true));
        assert_eq!(n(&s.findings(game("assetto-corsa"), &["Alex Rivera".into()]).0, "races"), Some(1.0));
        assert_eq!(before, ["race_out.json", "broken.json"].map(|f| storage::print(&d.join(f)).unwrap()));
        fs::remove_dir_all(&d).unwrap();
    }
}
