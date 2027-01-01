//! Requests about the program itself: new versions, the guide, bug reports, and the pages under Credits.
use super::{read, Api, Desktop, WindowAction};
use crate::{online::github, storage::{pc, program::Program}, version};
use serde::Deserialize;
use serde_json::{json, Value};
use std::time::{SystemTime, UNIX_EPOCH};

#[derive(Deserialize)]
struct Only { id: String }

#[derive(Deserialize)]
struct Switch { on: bool }

#[derive(Deserialize)]
struct Look { /** The person asked for it. */ hand: bool }

#[derive(Deserialize)]
struct Told { version: String }

#[derive(Deserialize)]
struct Report { title: String, body: String }

/// The pages Credits and the update window lead to. No other address is ever opened from there.
const PAGES: [(&str, &str); 2] = [("source", github::HOME), ("support", "https://ko-fi.com/ekouh")];

/// What the interface needs to know about the program at the start.
pub(super) fn now(p: &Program) -> Value { json!({ "guide": p.guide(), "offered": p.offered(), "updates": p.updates(), "updated": p.updating().filter(|(from, to)| to == version::TEXT && from != to).map(|u| u.0), "found": p.found().map(|(v, _, date)| json!({ "version": version::write(v), "date": date })) }) }

fn seconds() -> u64 { SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_secs()) }

fn keep(entries: &[(&str, Value)]) -> Result<Value, String> { if Program::change(entries) { Ok(json!({})) } else { Err("This setting could not be remembered.".into()) } }

impl<D: Desktop> Api<D> {
    pub(super) fn system(&self, call: &str, body: &[u8]) -> Option<Result<Value, String>> {
        Some(match call {
            "accounts-offered" => keep(&[("offered", true.into())]),
            "guide-seen" => keep(&[("tutorial", version::TEXT.into())]),
            "updates-switch" => read(body).and_then(|s: Switch| keep(&[("updates", s.on.into())])),
            "update-check" => read(body).map(|l: Look| self.look(l.hand)),
            "update-start" => { let known = self.release.lock().unwrap_or_else(|e| e.into_inner()).clone(); self.desktop.program().ok_or("StatRacers could not find out where it is on this PC.".into()).map(|p| json!(self.update.start(&p, known))) }
            "update-state" => Ok(json!(self.update.now())),
            // the answer only matters when it went wrong: otherwise this program ends now. The new one reads the look at once, so it is written before
            "update-restart" => { let file = { let mut s = self.session(); s.keep_look(); s.file.clone() }; self.update.restart(file.as_deref()).map(|()| { self.desktop.window(WindowAction::Close); json!({}) }) }
            "update-told" => read(body).and_then(|t: Told| keep(&[("told", t.version.into())])),
            "release-page" => { self.desktop.browse(&github::release_page(&Program::load().found().map(|f| f.1).unwrap_or_default())); Ok(json!({})) }
            "program-page" => read(body).map(|o: Only| { if let Some((_, page)) = PAGES.iter().find(|p| p.0 == o.id) { self.desktop.browse(page); } json!({}) }),
            "report-facts" => Ok(json!({ "windows": pc::windows(), "webview": wry::webview_version().unwrap_or_default() })),
            // `opened` is false when the text is too long for an address: then nothing has happened
            "report-page" => read(body).map(|r: Report| { let page = github::report_page(&r.title, &r.body); if let Some(p) = &page { self.desktop.browse(p); } json!({ "opened": page.is_some() }) }),
            _ => return None,
        })
    }
}

impl<D: Desktop> Api<D> {
    /// Asks GitHub for a newer version: at every start, if the person allows it, and whenever they want to know. Until 2.3.2 it was
    /// once a day, and whoever had started StatRacers shortly before a release heard nothing of it.
    fn look(&self, hand: bool) -> Value {
        let before = Program::load();
        if !hand && !before.updates() { return json!({ "state": "skipped" }); }
        let known = |r: Option<github::Release>| *self.release.lock().unwrap_or_else(|e| e.into_inner()) = r;
        match github::newest(seconds()) {
            Ok(Some(r)) if r.version > version::this() => {
                let v = version::write(r.version);
                Program::change(&[("found", json!({ "version": v, "tag": r.tag, "date": r.date }))]);
                let answer = json!({ "state": "available", "version": v, "date": r.date, "notes": r.notes, "quick": r.file.is_some(), "told": before.text("told") == v });
                known(Some(r));
                answer
            }
            Ok(_) => { known(None); Program::change(&[("found", Value::Null)]); json!({ "state": "current" }) }
            Err(p) => json!({ "state": "failed", "text": p.text, "until": p.until }),
        }
    }
}
