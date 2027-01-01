//! "Refresh data" and "Import all racing games" of the linked accounts, and the data of a game that is just being added: which
//! games a service is asked about, asking about one, and taking over what is new or has only moved on. The interface goes through
//! the games one by one, so that it can show how far it is and stop; until the very end nothing in the profile changes, and then
//! it is a single step. A new game only comes into the list together with its first values, so nothing empty is left behind.
use super::{games::begin, read, Api, Desktop};
use crate::{import::{self, Haul, Row, State}, model::{games::registry, racer::{today, Entry, GameProfile, Origin, Racer, Source, LIMITS, SURE}}, online::{self, keys, Link, Service, Trouble}};
use serde::Deserialize;
use serde_json::{json, Value};

/// See `online::fetch`. `run` is the number of the run the list was fetched for, `who` the service and the account.
pub(super) struct Shelf { run: u64, who: String, list: Value }

#[derive(Deserialize)]
struct Plan { racer: Racer, services: Vec<String> }

#[derive(Deserialize)]
struct One { game: String, service: String, run: u64 }

#[derive(Deserialize)]
struct Look { racer: Racer, service: String, run: u64 }

#[derive(Deserialize)]
struct Brought { /** The game's key in the driver's list. */ #[serde(default)] game: String, /** In its place for a game that is not in the list yet. */ add: Option<New>, haul: Haul }

#[derive(Clone, Deserialize)]
struct New { game: String, #[serde(default)] platform: String }

#[derive(Deserialize)]
struct Settle { racer: Racer, hauls: Vec<Brought>, /** As with `take`. */ #[serde(default)] levels: Vec<Option<u8>> }

/// The entries of one game that a service speaks about. The same game can be there for two platforms, and its values must not
/// count twice: those that already have values from this service go on, otherwise it is the platform the service knows best.
fn targets<'a>(games: &'a [GameProfile], id: &str, s: &Service) -> Vec<&'a GameProfile> {
    let place = |g: &GameProfile| s.platforms.iter().position(|p| *p == g.platform);
    let all: Vec<&GameProfile> = games.iter().filter(|g| g.game == id && (g.platform.is_empty() || place(g).is_some())).collect();
    let known: Vec<&GameProfile> = all.iter().filter(|g| g.entries.iter().flat_map(Entry::readings).any(|r| r.source.kind == Origin::Service && r.source.name == s.name)).copied().collect();
    if !known.is_empty() { return known; }
    all.into_iter().min_by_key(|g| place(g).unwrap_or(usize::MAX)).into_iter().collect()
}

/// Every question there is to ask, in the order of the driver's list.
fn plan(p: Plan) -> Value {
    let r = p.racer.tidy();
    let mut asks = Vec::new();
    for s in online::SERVICES.iter().filter(|s| p.services.iter().any(|x| x == s.id)) {
        let mut seen: Vec<&str> = Vec::new();
        for g in &r.games {
            let Some(game) = registry().game(&g.game).filter(|game| !seen.contains(&game.id.as_str()) && online::serves(s.id, game)) else { continue };
            seen.push(&game.id);
            let keys: Vec<&str> = targets(&r.games, &game.id, s).iter().map(|g| g.key.as_str()).collect();
            if !keys.is_empty() { asks.push(json!({ "service": s.id, "name": s.name, "game": game.id, "title": game.name, "keys": keys })); }
        }
    }
    json!({ "asks": asks })
}

/// Whether a value may be taken over without a look: into an empty place, or where the same source has only counted on. What the
/// person typed or corrected, and what came from anywhere else, is theirs to decide.
fn moved_on(r: &Row, source: &Source) -> bool { r.take && r.now.as_ref().is_none_or(|now| now.value.is_none() || (now.source == *source && now.was.is_empty())) }

/// Whether a source had anything to say about a game. A game that was bought and never started comes with nothing but zeros, and
/// they are no reason to put it into the list.
fn useful(h: &Haul) -> bool { h.findings.iter().any(|f| f.group.speaks() || f.value.as_ref().is_some_and(|v| v.number() != Some(0.0))) }

/// The place of a game that an account brings: the one it has already, else a new one. Nothing when there is no room.
fn place_for(r: &mut Racer, n: &New, service: &Service) -> Option<(String, bool)> {
    let game = registry().game(&n.game)?;
    if let Some(g) = targets(&r.games, &game.id, service).first() { return Some((g.key.clone(), false)); }
    if r.games.len() >= LIMITS.games { return None; }
    let platform = Some(&n.platform).filter(|p| game.platforms.contains(p)).or_else(|| game.platforms.first()).cloned().unwrap_or_default();
    let key = std::iter::once(game.id.clone()).chain((2..).map(|i| format!("{}-{i}", game.id))).find(|k| r.game(k).is_none())?;
    r.games.push(GameProfile { key: key.clone(), game: game.id.clone(), platform, ..GameProfile::default() });
    Some((key, true))
}

/// Takes over what has only moved on. For the rest it says in which games there is something to look at; the review shows it then.
/// `n` in each answer is the place of the haul in the request. `empty`: games that were not added, because in the end nothing came for them. `full`: those there was no room for.
fn settle(s: Settle) -> Value {
    let (mut r, mut any) = (s.racer.tidy(), false);
    let (mut games, mut new, mut empty, mut full) = (Vec::<Value>::new(), Vec::<String>::new(), Vec::<String>::new(), Vec::<String>::new());
    let title = |id: &str| registry().game(id).map(|g| g.name.clone()).unwrap_or_default();
    for (n, b) in s.hauls.iter().enumerate() {
        let mut haul = b.haul.clone();
        let key = match &b.add {
            None => b.game.clone(),
            Some(a) if !useful(&haul) => { if !empty.contains(&a.game) { empty.push(a.game.clone()); } continue }
            Some(a) => {
                let Some(s) = online::SERVICES.iter().find(|s| s.name == haul.source.name) else { continue };
                // it came into the list on a platform this account does not know: a game is there once
                if r.games.iter().any(|g| g.game == a.game) && targets(&r.games, &a.game, s).is_empty() { continue; }
                match place_for(&mut r, a, s) {
                    Some((key, made)) => { if made { new.push(key.clone()); } key }
                    None => { if !full.contains(&a.game) { full.push(a.game.clone()); } continue }
                }
            }
        };
        // a game that was removed meanwhile
        let Some(g) = r.game(&key) else { continue };
        // a service that knows a game only by its name is asked to be compared once. The new game is the one the account has under this
        // name, and where its values were accepted before, the name was right
        let sure = new.contains(&key) || g.entries.iter().any(|e| e.now.as_ref().is_some_and(|n| n.source == haul.source && n.value.is_some()));
        let named = sure && haul.source.kind == Origin::Service && haul.findings.iter().any(|f| f.sure < SURE);
        if named { for f in &mut haul.findings { f.sure = f.sure.max(SURE); } }
        let (mut rows, _) = import::review(&r, &key, &haul);
        if named { for x in &mut rows { x.checked = x.now.as_ref().is_some_and(|n| n.checked); } }
        let (good, rest): (Vec<Row>, Vec<Row>) = rows.into_iter().partition(|x| x.state == State::Same || moved_on(x, &haul.source));
        // older than what is there, or known before: nothing to decide
        let look = rest.iter().filter(|x| x.state != State::Older).count();
        let (taken, left) = match import::take(&mut r, &key, &haul.source, &good, &today()) { Ok(t) => (t.values, t.left), Err(_) => (0, good.iter().filter(|x| x.take).count()) };
        any |= taken > 0;
        games.push(json!({ "n": n, "game": key, "service": haul.source.name, "taken": taken, "look": look, "left": left, "found": haul.findings.len(), "new": new.contains(&key) }));
    }
    // only what was made here can go again, and only while there is nothing in it
    for key in new.iter().filter(|k| !games.iter().any(|g| g["game"] == k.as_str() && (g["taken"] != 0 || g["look"] != 0))) {
        if let Some(g) = r.game(key) { empty.push(g.game.clone()); }
        r.games.retain(|g| g.key != *key);
    }
    games.retain(|g| r.games.iter().any(|x| g["game"] == x.key.as_str()));
    // what one service had nothing about can have come from another one
    empty.retain(|id| !r.games.iter().any(|g| g.game == *id));
    let began = any && begin(&mut r, s.levels);
    json!({ "games": games, "began": began, "empty": empty.iter().map(|id| title(id)).collect::<Vec<_>>(), "full": full.iter().map(|id| title(id)).collect::<Vec<_>>(), "racer": r.tidy() })
}

/// What there is to ask about the games of an account: new ones first, because some services only answer so often in an hour, and
/// what is there already comes again with the next look anyway.
fn asks_of(l: &online::Library, s: &Service, r: &Racer) -> Value {
    let (mut new, mut old, mut idle, mut elsewhere) = (vec![], vec![], vec![], vec![]);
    let from = |g: &GameProfile, ours: bool| g.entries.iter().filter_map(|e| e.now.as_ref()).any(|n| n.source.kind == Origin::Service && (n.source.name == s.name) == ours);
    for o in &l.games {
        let ask = |keys: Vec<&str>, add: Value| json!({ "service": s.id, "name": s.name, "game": o.game.id, "title": o.game.name, "keys": keys, "add": add });
        if r.games.iter().any(|g| g.game == o.game.id) {
            let there = targets(&r.games, &o.game.id, s);
            // the same game on another platform, or filled by another account: a second copy of it is no news
            if there.is_empty() || there.iter().all(|g| from(g, false) && !from(g, true)) { elsewhere.push(&o.game.name); } else { old.push(ask(there.iter().map(|g| g.key.as_str()).collect(), Value::Null)); }
        } else if o.played { new.push(ask(vec![], json!({ "game": o.game.id, "platform": o.platform }))); } else { idle.push(&o.game.name); }
    }
    new.append(&mut old);
    json!({ "asks": new, "idle": idle, "elsewhere": elsewhere, "others": l.others })
}

impl<D: Desktop> Api<D> {
    pub(super) fn accounts(&self, call: &str, body: &[u8]) -> Option<Result<Value, String>> {
        Some(match call {
            "refresh-plan" => read(body).map(plan),
            "refresh-ask" => read(body).and_then(|o: One| self.refresh_one(&o)),
            "refresh-take" => read(body).map(settle),
            "library" => read(body).and_then(|l: Look| self.library(&l)),
            _ => return None,
        })
    }

    /// The account a service was connected with, and its key.
    pub(super) fn account(&self, id: &str) -> Result<(Link, String), String> {
        let link = self.connections().link(id).cloned().unwrap_or_default();
        if !link.on { return Err("This service is switched off.".into()); }
        Ok((link, keys::load(id).ok_or("This service is not connected yet.")?.text))
    }

    /// What one service has about one game. Trouble is an answer here, because the interface goes on with the others.
    fn refresh_one(&self, o: &One) -> Result<Value, String> {
        let g = registry().game(&o.game).ok_or("This game is not in the list.")?;
        Ok(match self.asked(&o.service, o.run, |key, link, list| online::fetch(&o.service, key, link, g, list)) { Ok((haul, short)) => json!({ "useful": useful(&haul), "haul": haul, "trouble": short.map(|t| t.json()) }), Err(t) => json!({ "trouble": t.json() }) })
    }

    /// Which racing games an account has, and what there is to ask about them.
    fn library(&self, l: &Look) -> Result<Value, String> {
        let s = online::service(&l.service).ok_or("This service is not known.")?;
        Ok(match self.asked(s.id, l.run, |key, link, list| online::library(s.id, key, link, list)) { Ok(found) => asks_of(&found, s, &l.racer.clone().tidy()), Err(t) => json!({ "trouble": t.json() }) })
    }

    /// Asks the account of the driver on screen something. A list that serves the whole run is kept until the next one.
    fn asked<T>(&self, service: &str, run: u64, ask: impl FnOnce(&str, &Link, &mut Option<Value>) -> Result<T, Trouble>) -> Result<T, Trouble> {
        // signed out, switched off or given to another driver while the run was going on
        let (link, key) = self.mine(service).map_err(|e| if self.account(service).is_ok() { Trouble::Other(e) } else { Trouble::Key(e) })?;
        let who = format!("{service}/{}", link.id);
        let mut list = self.shelf().take().filter(|s| s.run == run && s.who == who).map(|s| s.list);
        let got = ask(&key, &link, &mut list);
        if let Some(list) = list { *self.shelf() = Some(Shelf { run, who, list }); }
        self.service_said(service, &key, got.as_ref().err());
        got
    }

    fn shelf(&self) -> std::sync::MutexGuard<'_, Option<Shelf>> { self.shelf.lock().unwrap_or_else(|e| e.into_inner()) }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn racer(games: Value) -> Racer { serde_json::from_value(json!({ "games": games })).unwrap() }
    fn asks(r: &Racer, services: &[&str]) -> Vec<(String, String, Vec<String>)> {
        let v = plan(Plan { racer: r.clone(), services: services.iter().map(|s| s.to_string()).collect() });
        v["asks"].as_array().unwrap().iter().map(|a| (a["service"].as_str().unwrap().into(), a["game"].as_str().unwrap().into(), a["keys"].as_array().unwrap().iter().map(|k| k.as_str().unwrap().into()).collect())).collect()
    }

    #[test]
    fn only_games_a_service_knows_are_asked_about_and_none_counts_twice() {
        let r = racer(json!([{ "key": "a", "game": "iracing", "platform": "PC" }, { "key": "b", "game": "gran-turismo-7", "platform": "PlayStation" }, { "key": "c", "game": "forza-horizon-5", "platform": "PC" }, { "key": "d", "game": "forza-horizon-5", "platform": "Xbox" }, { "key": "e", "name": "My own", "platform": "PC" }]));
        let one = |s: &str, g: &str, k: &str| (s.to_string(), g.to_string(), vec![k.to_string()]);
        assert_eq!(asks(&r, &["garage61"]), [one("garage61", "iracing", "a")]);
        assert_eq!(asks(&r, &["steam"]), [one("steam", "iracing", "a"), one("steam", "forza-horizon-5", "c")]);
        // on both platforms: the one on Xbox, unless the other one already has values from there
        assert_eq!(asks(&r, &["xbox"]), [one("xbox", "forza-horizon-5", "d")]);
        let mut known = r.clone();
        known.games[2].entries = serde_json::from_value(json!([{ "key": "playtime", "now": { "value": 60, "source": { "kind": "service", "name": "Xbox (through OpenXBL)" } } }])).unwrap();
        assert_eq!(asks(&known, &["xbox"]), [one("xbox", "forza-horizon-5", "c")]);
        assert!(asks(&r, &[]).is_empty() && asks(&racer(json!([])), &["steam", "xbox", "garage61"]).is_empty());
    }

    fn bring(service: &str, game: &str, platform: &str, values: Value) -> Brought {
        let findings: Vec<Value> = values.as_object().unwrap().iter().map(|(k, v)| json!({ "stat": k, "label": k, "kind": if k == "playtime" { "duration" } else { "count" }, "value": v[0], "unit": if k == "playtime" { "s" } else { "" }, "sure": v[1] })).collect();
        serde_json::from_value(json!({ "add": { "game": game, "platform": platform }, "haul": { "source": { "kind": "service", "name": service }, "checked": true, "findings": findings } })).unwrap()
    }
    fn keys(v: &Value) -> Vec<&str> { v["racer"]["games"].as_array().unwrap().iter().map(|g| g["key"].as_str().unwrap()).collect() }

    #[test]
    fn a_new_game_comes_with_values_or_not_at_all() {
        let mine = json!([{ "key": "own", "name": "My own", "platform": "PC" }, { "key": "gt7", "game": "gran-turismo-7", "platform": "PlayStation" }]);
        let go = |r: Racer, hauls: Vec<Brought>| settle(Settle { racer: r, hauls, levels: vec![] });
        let v = go(racer(mine.clone()), vec![
            bring("Steam", "forza-horizon-5", "PC", json!({ "playtime": [7200, 100], "achievements": [0, 100] })),
            bring("Steam", "nfs-heat", "PC", json!({ "playtime": [0, 100], "achievements": [0, 100] })),
            bring("Steam", "iracing", "PC", json!({})),
        ]);
        // the empty games of the driver's own are none of this business
        assert_eq!((keys(&v), &v["empty"]), (vec!["own", "gt7", "forza-horizon-5"], &json!(["Need for Speed Heat", "iRacing"])));
        assert_eq!((v["games"].as_array().unwrap().len(), v["games"][0]["new"].as_bool(), v["games"][0]["taken"].as_i64()), (1, Some(true), Some(2)));
        assert_eq!(v["racer"]["games"][2]["platform"], "PC");
        // once more: nothing twice, and nothing to decide
        let r: Racer = serde_json::from_value(v["racer"].clone()).unwrap();
        let again = go(r, vec![bring("Steam", "forza-horizon-5", "PC", json!({ "playtime": [7200, 100], "achievements": [0, 100] }))]);
        assert_eq!((keys(&again), again["games"][0]["taken"].as_i64(), again["games"][0]["look"].as_i64(), again["games"][0]["new"].as_bool()), (vec!["own", "gt7", "forza-horizon-5"], Some(0), Some(0), Some(false)));
        // on a console already: the copy on the PC does not become a second game
        let console = go(racer(json!([{ "key": "a", "game": "forza-horizon-5", "platform": "Xbox" }])), vec![bring("Steam", "forza-horizon-5", "PC", json!({ "playtime": [60, 100] }))]);
        assert_eq!((keys(&console), console["games"].as_array().unwrap().len()), (vec!["a"], 0));
        // a full list stays as it is
        let many: Vec<Value> = (0..LIMITS.games).map(|i| json!({ "key": format!("k{i}"), "name": format!("Game {i}"), "platform": "PC" })).collect();
        let full = go(racer(json!(many)), vec![bring("Steam", "nfs-heat", "PC", json!({ "playtime": [60, 100] }))]);
        assert_eq!((keys(&full).len(), &full["full"], &full["empty"]), (LIMITS.games, &json!(["Need for Speed Heat"]), &json!([])));
    }

    #[test]
    fn a_game_known_by_its_name_is_compared_once_and_then_goes_on() {
        let xbox = "Xbox (through OpenXBL)";
        let go = |r: Racer, hauls: Vec<Brought>| settle(Settle { racer: r, hauls, levels: vec![] });
        let v = go(racer(json!([])), vec![bring(xbox, "nfs-undercover", "Xbox", json!({ "playtime": [600, 70] }))]);
        let now = &v["racer"]["games"][0]["entries"][0]["now"];
        assert_eq!((v["games"][0]["taken"].as_i64(), now["value"].as_i64(), now["checked"].as_bool()), (Some(1), Some(600), Some(false)), "taken over, and said to be unchecked");
        let next = go(serde_json::from_value(v["racer"].clone()).unwrap(), vec![bring(xbox, "nfs-undercover", "Xbox", json!({ "playtime": [900, 70] }))]);
        assert_eq!((next["games"][0]["taken"].as_i64(), next["games"][0]["look"].as_i64(), next["racer"]["games"][0]["entries"][0]["now"]["value"].as_i64()), (Some(1), Some(0), Some(900)));
        assert_eq!(next["racer"]["games"][0]["entries"][0]["now"]["checked"], false);
        // in a game that was there before, a name alone still is a question
        let there = go(racer(json!([{ "key": "u", "game": "nfs-undercover", "platform": "Xbox" }])), vec![bring(xbox, "nfs-undercover", "Xbox", json!({ "playtime": [900, 70] }))]);
        assert_eq!((there["games"][0]["taken"].as_i64(), there["games"][0]["look"].as_i64()), (Some(0), Some(1)));
    }

    #[test]
    fn a_library_is_asked_about_new_games_first_and_no_copies() {
        let owned = |id: &str, platform: &'static str, played| online::Owned { game: registry().game(id).unwrap(), platform, played };
        let steam = online::service("steam").unwrap();
        let from = |name: &str| json!([{ "key": "playtime", "now": { "value": 60, "source": { "kind": "service", "name": name } } }]);
        let r = racer(json!([{ "key": "a", "game": "f1-23", "platform": "PC", "entries": from("Steam") }, { "key": "b", "game": "forza-horizon-5", "platform": "Xbox" }, { "key": "c", "game": "forza-horizon-4", "platform": "PC", "entries": from("Xbox (through OpenXBL)") }, { "key": "d", "game": "iracing", "platform": "PC" }]));
        let v = asks_of(&online::Library { games: vec![owned("f1-23", "PC", true), owned("forza-horizon-5", "PC", true), owned("forza-horizon-4", "PC", true), owned("iracing", "PC", false), owned("nfs-heat", "PC", true), owned("nfs-payback", "PC", false)], others: 7 }, steam, &r);
        let asks: Vec<(&str, bool, usize)> = v["asks"].as_array().unwrap().iter().map(|a| (a["game"].as_str().unwrap(), a["add"].is_object(), a["keys"].as_array().unwrap().len())).collect();
        assert_eq!(asks, [("nfs-heat", true, 0), ("f1-23", false, 1), ("iracing", false, 1)]);
        assert_eq!((&v["idle"], &v["elsewhere"], &v["others"]), (&json!(["Need for Speed Payback"]), &json!(["Forza Horizon 5", "Forza Horizon 4"]), &json!(7)));
    }

    #[test]
    fn only_what_moved_on_is_taken_over() {
        let steam = json!({ "kind": "service", "name": "Steam" });
        let entry = |now: Value| json!([{ "key": "g", "game": "forza-horizon-5", "platform": "PC", "entries": [{ "key": "playtime", "now": now }] }]);
        let haul: Haul = serde_json::from_value(json!({ "source": steam, "checked": true, "findings": [{ "stat": "playtime", "label": "Playtime", "kind": "duration", "value": 7200, "unit": "s", "sure": 100 }] })).unwrap();
        let go = |games: Value| settle(Settle { racer: racer(games), hauls: vec![Brought { game: "g".into(), add: None, haul: haul.clone() }], levels: vec![] });
        let said = |v: &Value| (v["games"][0]["taken"].as_i64().unwrap(), v["games"][0]["look"].as_i64().unwrap(), v["racer"]["games"][0]["entries"][0]["now"]["value"].as_i64());
        let day = "2026-01-02";
        assert_eq!(said(&go(json!([{ "key": "g", "game": "forza-horizon-5", "platform": "PC" }]))), (1, 0, Some(7200)));
        assert_eq!(said(&go(entry(json!({ "value": 3600, "unit": "s", "date": day, "source": steam })))), (1, 0, Some(7200)));
        assert_eq!(said(&go(entry(json!({ "value": 7200, "unit": "s", "date": day, "source": steam })))), (0, 0, Some(7200)));
        // less than before, typed, corrected, or from somewhere else: the person looks, and nothing changes by itself
        for now in [json!({ "value": 9000, "source": steam }), json!({ "value": 3600, "source": { "kind": "typed" }, "checked": true }), json!({ "value": 3600, "source": steam, "was": "50 min", "checked": true }), json!({ "value": 3600, "source": { "kind": "service", "name": "Xbox (through OpenXBL)" } }), json!({ "value": 3600, "source": { "kind": "game", "name": "Steam on this PC" } })] {
            let mut now = now;
            (now["unit"], now["date"]) = ("s".into(), day.into());
            let (v, was) = (go(entry(now.clone())), now["value"].as_i64());
            assert_eq!(said(&v), (0, 1, was), "{now}");
            assert!(v["racer"]["games"][0]["entries"][0]["others"].is_null(), "what is undecided is not written down as decided");
        }
        // a picture that knows more is no reason to ask
        assert_eq!(said(&go(entry(json!({ "value": 9000, "unit": "s", "date": day, "source": { "kind": "picture" }, "file": "C:/a.png" })))), (0, 0, Some(9000)));
        assert_eq!(settle(Settle { racer: racer(json!([])), hauls: vec![Brought { game: "g".into(), add: None, haul }], levels: vec![] })["games"], json!([]));
    }
}
