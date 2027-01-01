//! Requests about games: which ways of getting values there are, reading them from every source, the review, and taking them over.
//! The driver's games travel with each request and come back changed, so the interface can undo an import like any other edit.
use super::{cancelled, drivers, name, read, Api, Desktop, Pick, PICTURE_LIMIT};
use crate::{import::{self, learned, picture, readers::{self, Scan}, table::Table, Finding, Haul, Row}, model::{games::{growth, registry, Game, Stat}, normal::{self, Learned, Lesson, Names}, portfolio::portfolio, racer::{Origin, Racer, Source}, ratings::{levels, ratings, shares, support}, value::{parse, Kind}}, online::{self, ai, keys}, storage::{self, mark}};
use serde::Deserialize;
use serde_json::{json, Value};
use std::{path::PathBuf, sync::atomic::{AtomicU64, Ordering}};

#[derive(Deserialize)]
struct Of { game: String, #[serde(default)] platform: String }

#[derive(Deserialize)]
struct FromPicture { game: String, #[serde(default)] name: String, path: PathBuf, /** Which picture of the import this is. */ #[serde(default)] n: usize, /** The person has allowed this picture to be sent to the AI service. */ #[serde(default)] send: bool, /** Statistics the person added to this game themselves. */ #[serde(default)] own: Vec<Own> }

#[derive(Deserialize)]
struct Own { label: String, kind: Kind }

#[derive(Deserialize)]
struct FromData { game: String, #[serde(default)] name: String, path: PathBuf, line: Option<usize>, #[serde(default)] own: Vec<Own> }

#[derive(Deserialize)]
struct FromFolder { game: String, reader: String, place: Option<PathBuf> }

#[derive(Deserialize)]
struct Who { /** The look into the files this is about. */ scan: u64, who: Vec<String> }

#[derive(Deserialize)]
struct Fetch { game: String, service: String }

#[derive(Deserialize)]
struct Review { racer: Racer, /** The game's key in the driver's list. */ game: String, haul: Haul }

#[derive(Deserialize)]
struct Take { racer: Racer, game: String, source: Source, rows: Vec<Row>, /** The nine driver statistics as they are now. With the first import the games begin to set them. */ #[serde(default)] levels: Vec<Option<u8>> }

#[derive(Deserialize)]
struct Drop { racer: Racer, game: String, place: String }

#[derive(Deserialize)]
struct Choose { racer: Racer, game: String, entry: String, n: usize }

#[derive(Deserialize)]
struct Assign { racer: Racer, game: String, entry: String, /** The statistic it really is. */ stat: String }

#[derive(Deserialize)]
struct Taught { game: String, #[serde(default)] name: String, /** The name to forget. */ #[serde(default)] key: String }

#[derive(Deserialize)]
struct Typed { /** Missing for something of the person's own: then the text itself says what it is. */ kind: Option<Kind>, text: String, #[serde(default)] unit: String, #[serde(default)] words: Vec<String> }

#[derive(Deserialize)]
struct Whose { racer: Racer }

/// The last look into the game's files, kept until the person has said which of the names in them are theirs.
pub(super) struct Looked { number: u64, scan: Scan, game: &'static Game, reader: &'static readers::Reader }

fn next() -> u64 { static NUMBER: AtomicU64 = AtomicU64::new(1); NUMBER.fetch_add(1, Ordering::Relaxed) }

fn game(id: &str) -> Result<&'static Game, String> { registry().game(id).ok_or_else(|| "This game is not in the list.".into()) }

fn haul(kind: Origin, source: &str, findings: Vec<Finding>, notes: Vec<String>, checked: bool, files: Vec<String>) -> Value {
    json!({ "haul": Haul { source: Source { kind, name: source.into() }, findings, notes, checked, files, ..Haul::default() } })
}

/// The same for one picture or table the person chose. Its contents and its time come along, so that it is known again.
fn haul_of(kind: Origin, source: &str, findings: Vec<Finding>, file: &std::path::Path, bytes: &[u8]) -> Value {
    json!({ "haul": Haul { source: Source { kind, name: source.into() }, findings, files: vec![file.to_string_lossy().into_owned()], prints: vec![mark::fingerprint(bytes)], taken: vec![mark::taken(file)], ..Haul::default() } })
}

/// Everything a name in a source can mean in this game: its own statistics, those many games have, and the person's own.
fn meanings(game: &str, name: &str, own: &[Own]) -> (Vec<Stat>, Learned) {
    let mut stats: Vec<Stat> = registry().rules(game).map(|g| g.all().cloned().collect()).unwrap_or_default();
    stats.extend(own.iter().enumerate().map(|(i, o)| Stat::own(format!("own:{i}"), &o.label, o.kind)));
    (stats, learned::of(game, name))
}
/// The person's own statistics are found by their name again.
fn unnumbered(mut f: Finding) -> Finding { if f.stat.as_ref().is_some_and(|s| s.starts_with("own:")) { f.stat = None; } f }

/// What the person has taught about the names in one game, in words.
fn taught(game: &str, name: &str) -> Value {
    let rules = registry().rules(game);
    json!({ "names": learned::of(game, name).into_iter().map(|(key, l)| json!({ "key": key, "said": l.said, "means": l.stat.as_ref().and_then(|s| rules?.any(s)).map(|s| &s.name) })).collect::<Vec<_>>() })
}

const GONE: &str = "This game is not in the profile any more.";

/// All games together: the totals, the nine driver statistics that follow from them, what each game brings to them, and what
/// every game got its values from.
fn together(r: &Racer) -> Value {
    let mut v = json!(portfolio(r));
    let nine = ratings(r);
    v["levels"] = json!(levels(r, &nine));
    v["ratings"] = json!(nine);
    v["shares"] = r.games.iter().map(|g| (g.key.clone(), json!(shares(g)))).collect::<serde_json::Map<_, _>>().into();
    v["places"] = r.games.iter().map(|g| (g.key.clone(), json!(g.places()))).collect::<serde_json::Map<_, _>>().into();
    v
}

/// The games take over the nine when they first say something about them, so that the message comes at that moment and not before.
pub(super) fn begin(r: &mut Racer, levels: Vec<Option<u8>>) -> bool {
    let began = r.nine.mode.is_empty() && levels.len() == crate::model::catalog::STATS.len() && ratings(r).iter().any(|x| x.value.is_some());
    if began { (r.nine.mode, r.nine.own) = ("games".into(), levels); }
    began
}

fn take(t: Take) -> Result<Value, String> {
    let mut r = t.racer.tidy();
    let (id, title, lessons) = { let g = r.game(&t.game).ok_or(GONE)?; (g.game.clone(), g.title().to_string(), import::lessons(g, &t.rows)) };
    let import::Taken { values: n, left } = import::take(&mut r, &t.game, &t.source, &t.rows, &crate::model::racer::today())?;
    let began = n > 0 && begin(&mut r, t.levels);
    let learned = learned::add(&id, &title, lessons);
    Ok(json!({ "taken": n, "left": left, "began": began, "learned": learned, "racer": r.tidy() }))
}

/// Something of the person's own turns out to be a statistic of the list: its values go there, and its name is known from then on.
fn assign(a: Assign) -> Result<Value, String> {
    let mut r = a.racer.tidy();
    let g = r.game_mut(&a.game).ok_or(GONE)?;
    let stat = g.stat(&a.stat).ok_or("This game does not have that statistic.")?;
    let name = g.become_stat(&a.entry, stat)?;
    let (id, title) = (g.game.clone(), g.title().to_string());
    for side in [&mut r.card.info, &mut r.card.trading] { for p in side.picks.iter_mut().filter(|p| p.game == a.game && p.entry == a.entry) { p.entry.clone_from(&stat.id); } }
    let learned = learned::add(&id, &title, [(normal::key(&name), Lesson { said: normal::readable(&name), stat: Some(stat.id.clone()) })].into());
    Ok(json!({ "learned": learned, "name": stat.name, "racer": r.tidy() }))
}

impl<D: Desktop> Api<D> {
    /// Answers a request about games, or nothing if it is not one.
    pub(super) fn games(&self, call: &str, body: &[u8]) -> Option<Result<Value, String>> {
        Some(match call {
            "methods" => read(body).and_then(|o: Of| self.methods(&o)),
            "pick-pictures" => Ok(self.pick(Pick::Pictures)),
            "pick-data" => Ok(self.pick(Pick::Data)),
            "pick-folder" => Ok(self.choose(D::choose_folder).map_or_else(cancelled, |p| { self.trust(&p); json!({ "path": p }) })),
            "from-picture" => read(body).and_then(|f: FromPicture| self.take_picture(&f)),
            "from-data" => read(body).and_then(|f: FromData| self.take_data(&f)),
            "from-folder" => read(body).and_then(|f: FromFolder| self.take_folder(&f)),
            "from-people" => read(body).and_then(|w: Who| {
                let v = self.take_people(w.scan, &w.who)?;
                if let Some(l) = self.scan().as_ref().filter(|l| l.number == w.scan) { drivers::remember(l.reader.id, &l.scan.people, &w.who); }
                Ok(v)
            }),
            "from-service" => read(body).and_then(|f: Fetch| self.take_service(&f)),
            "review" => read(body).map(|r: Review| { let (rows, notes) = import::review(&r.racer.tidy(), &r.game, &r.haul); json!({ "rows": rows, "notes": notes }) }),
            "take" => read(body).and_then(take),
            // what a game could bring to the nine, before it is added
            "support" => read(body).and_then(|o: Of| Ok(json!({ "shares": support(registry().rules(&o.game).ok_or(GONE)?, &o.platform) }))),
            "drop-source" => read(body).and_then(|d: Drop| { let mut r = d.racer.tidy(); let n = r.game_mut(&d.game).ok_or(GONE)?.drop_place(&d.place); Ok(json!({ "gone": n, "racer": r.tidy() })) }),
            "choose" => read(body).and_then(|c: Choose| {
                let mut r = c.racer.tidy();
                let g = r.game_mut(&c.game).ok_or(GONE)?;
                let stat = g.stat(&c.entry);
                let e = g.entry_mut(&c.entry).ok_or("This value is not there any more.")?;
                e.choose(stat.map_or_else(|| growth(e.kind, None), Stat::growth), c.n);
                Ok(json!({ "racer": r.tidy() }))
            }),
            "assign" => read(body).and_then(assign),
            "taught" => read(body).map(|t: Taught| taught(&t.game, &t.name)),
            "forget-name" => read(body).and_then(|t: Taught| if learned::forget(&t.game, &t.name, &t.key) { Ok(taught(&t.game, &t.name)) } else { Err("This could not be changed on the disk.".into()) }),
            "value" => read(body).map(|t: Typed| match t.kind {
                Some(k) => parse(k, &t.text, &t.unit, &t.words).map_or_else(|| json!({}), |p| json!({ "kind": k, "value": p.value, "unit": p.unit })),
                None => { let (kind, value, unit) = import::guess(&t.text); json!({ "kind": kind, "value": value, "unit": unit }) }
            }),
            "portfolio" => read(body).map(|w: Whose| together(&w.racer.tidy())),
            _ => return None,
        })
    }

    fn pick(&self, what: Pick) -> Value {
        let files = self.choose(|d| Some(d.choose_files(what)).filter(|f| !f.is_empty()));
        files.map_or_else(cancelled, |f| { for p in &f { self.trust(p); } json!({ "paths": f }) })
    }

    /// Every way there is for this game on this platform. Ways that do not exist are not in here, so nothing is offered that cannot work.
    fn methods(&self, o: &Of) -> Result<Value, String> {
        let Some(g) = registry().game(&o.game) else { return Ok(json!({ "pictures": picture::ready(), "folders": [], "exports": [], "services": [] })) };
        let (picked, own): (Vec<_>, Vec<_>) = readers::readers_for(g, &o.platform).into_iter().partition(|r| r.picked);
        let (now, owners) = { let owners = self.owned().0; (self.connections(), owners) };
        let service = |s: &online::Service| { let link = now.link(s.id).cloned().unwrap_or_default(); json!({ "id": s.id, "name": s.name, "state": online::state(s.id, &link, keys::load(s.id).is_some(), Some(g)), "account": link.name, "trouble": link.trouble, "use": owners.iter().find(|o| o.0 == s.id).map(|o| o.1.json()) }) };
        Ok(json!({
            "pictures": picture::ready(),
            "folders": own.iter().map(|r| json!({ "id": r.id, "name": r.name, "about": r.about, "places": r.places(g) })).collect::<Vec<_>>(),
            "exports": picked.iter().map(|r| json!({ "id": r.id, "name": r.name, "about": r.about })).collect::<Vec<_>>(),
            // Steam is only asked about games that were played there
            "services": online::SERVICES.iter().filter(|s| online::serves(s.id, g) && (o.platform.is_empty() || s.platforms.contains(&o.platform.as_str()))).map(service).collect::<Vec<_>>(),
        }))
    }

    fn take_picture(&self, f: &FromPicture) -> Result<Value, String> {
        if !self.is_known(&f.path) { return Err(format!("{} is on another computer.", name(&f.path))); }
        let problem = |e: String| format!("{}: {}", name(&f.path), e.trim_end_matches('.'));
        let size = std::fs::metadata(&f.path).map_err(|e| problem(storage::plain(&e)))?.len();
        if size > PICTURE_LIMIT { return Err(problem("the file is too large".into())); }
        let bytes = std::fs::read(&f.path).map_err(|e| problem(storage::plain(&e)))?;
        let title = registry().game(&f.game).map_or(f.name.as_str(), |g| &g.name);
        let (stats, taught) = meanings(&f.game, &f.name, &f.own);
        let names = Names::new(&stats, &taught);
        let (kind, source, found) = if f.send {
            let (settings, key) = self.ai_ready()?;
            let found = ai::read(&settings, &key, title, &names, &picture::for_sending(&bytes).map_err(problem)?);
            self.service_said("ai", &key, found.as_ref().err());
            (Origin::Ai, settings.receiver(), found.map_err(|t| t.text().to_string())?)
        } else { (Origin::Picture, String::new(), picture::read(&bytes, &names).map_err(problem)?) };
        let found = found.into_iter().map(|mut x| { x.from = f.n; if let Some((n, _)) = &mut x.spot { *n = f.n; } unnumbered(x) }).collect();
        Ok(haul_of(kind, &source, found, &f.path, &bytes))
    }

    /// A table, a list, or results a game's site offers for downloading.
    fn take_data(&self, f: &FromData) -> Result<Value, String> {
        if !self.is_known(&f.path) { return Err(format!("{} is on another computer.", name(&f.path))); }
        let g = registry().rules(&f.game);
        if let Some(g) = g {
            // a result file of the game itself says more than a table of names and numbers
            for r in readers::READERS.iter().filter(|r| g.files.iter().any(|x| x == r.id) && r.knows(&f.path)) {
                let (number, scan) = (next(), readers::scan(r, g, std::slice::from_ref(&f.path)));
                if scan.read > 0 { return Ok(self.looked(number, scan, g, r)); }
            }
        }
        if std::fs::metadata(&f.path).is_ok_and(|m| m.len() > 40 << 20) { return Err(format!("{} is too large.", name(&f.path))); }
        let problem = |e: String| format!("{} could not be used: {e}.", name(&f.path));
        let bytes = std::fs::read(&f.path).map_err(|e| problem(storage::plain(&e)))?;
        let t = storage::read_text(&f.path).and_then(|t| Table::read(&t)).map_err(problem)?;
        if f.line.is_none() && !t.lines.is_empty() { return Ok(json!({ "lines": t.lines })); }
        let (stats, taught) = meanings(&f.game, &f.name, &f.own);
        let (found, left) = t.findings(&Names::new(&stats, &taught), f.line.unwrap_or(0));
        // another line of the same table is another driver, not the same values again
        let mut answer = haul_of(Origin::File, &name(&f.path), found.into_iter().map(unnumbered).collect(), &f.path, &[&bytes[..], &f.line.unwrap_or(0).to_le_bytes()[..]].concat());
        if left > 0 { answer["haul"]["notes"] = json!([format!("The file has {left} more lines that are no known statistic. They were left out.")]); }
        Ok(answer)
    }

    fn take_folder(&self, f: &FromFolder) -> Result<Value, String> {
        let g = game(&f.game)?;
        let r = readers::reader(&f.reader).filter(|r| readers::readers_for(g, "").iter().any(|x| x.id == r.id)).ok_or("This game has no files StatRacers can read.")?;
        let places = match &f.place { Some(p) if !self.is_known(p) => return Err("This folder is on another computer.".into()), Some(p) => vec![p.clone()], None => r.places(g) };
        let (number, scan) = (next(), readers::scan(r, g, &places));
        if scan.read == 0 {
            let more = scan.refused.first().map(|x| format!(" {} could not be read, for example {x}.", match scan.refused.len() { 1 => "One file".into(), n => format!("{n} files") })).unwrap_or_default();
            return Err(format!("Nothing to import was found there.{more}"));
        }
        Ok(self.looked(number, scan, g, r))
    }

    /// Asks who the person is when the files name several drivers; with only one there is nothing to ask. Once they have said it,
    /// they are found by themselves in every later file of this kind, and asked again only when they are not in it.
    /// A look that was given up may end after the one that followed it, and must not take its place.
    fn looked(&self, number: u64, scan: Scan, game: &'static Game, reader: &'static readers::Reader) -> Value {
        let mut v = json!({ "scan": number, "read": scan.read, "refused": scan.refused.len(), "people": scan.people });
        let known = drivers::of(reader.id);
        let mut mine = drivers::among(&known, &scan.people);
        // which account of Steam is meant was already chosen when it was connected
        if known.is_empty() && reader.id == "steam-local" { if let Some(me) = drivers::on_steam(&self.connections().steam.id) { mine = drivers::among(&[me], &scan.people); } }
        if !mine.is_empty() { v["me"] = json!(scan.people.iter().filter(|p| mine.contains(&p.id)).map(|p| if p.name.is_empty() { &p.id } else { &p.name }).collect::<Vec<_>>()); }
        let alone: Option<Vec<String>> = if !mine.is_empty() { Some(mine) } else { (scan.people.is_empty() || (known.is_empty() && scan.people.len() < 2)).then(|| scan.people.iter().map(|p| p.id.clone()).collect()) };
        { let mut last = self.scan(); if last.as_ref().is_none_or(|l| l.number < number) { *last = Some(Looked { number, scan, game, reader }); } }
        if let Some(who) = alone { if let Ok(h) = self.take_people(number, &who) { v["haul"] = h["haul"].clone(); } }
        v
    }

    fn take_people(&self, number: u64, who: &[String]) -> Result<Value, String> {
        let now = self.scan();
        let l = now.as_ref().filter(|l| l.number == number).ok_or("The files have to be read again first.")?;
        let (found, mut notes) = l.scan.findings(l.game, who);
        if !l.scan.refused.is_empty() { notes.push(format!("{} could not be read and {} left out.", match l.scan.refused.len() { 1 => "One file".into(), n => format!("{n} files") }, if l.scan.refused.len() == 1 { "was" } else { "were" })); }
        let first = l.scan.files.first().map(|f| f.to_string_lossy().into_owned());
        let kind = if l.reader.id == "steam-local" { "Steam on this PC" } else { "" };
        Ok(haul(Origin::Game, kind, found, notes, true, first.into_iter().collect()))
    }

    fn take_service(&self, f: &Fetch) -> Result<Value, String> {
        let g = game(&f.game)?;
        let (link, key) = self.mine(&f.service)?;
        let got = online::fetch(&f.service, &key, &link, g, &mut None);
        self.service_said(&f.service, &key, got.as_ref().err());
        got.map(|(h, _)| json!({ "haul": h })).map_err(|t| t.text().to_string())
    }
}
