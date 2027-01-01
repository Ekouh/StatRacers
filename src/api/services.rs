//! Requests about the linked accounts and the AI service: switching them on and off, connecting, checking, signing out, and what
//! state each is in.
use super::{drivers, read, Api, Desktop};
use crate::{import::readers, model::games::registry, online::{self, ai, keys, Connections, Link, State, Trouble}};
use serde::Deserialize;
use serde_json::{json, Value};
use std::sync::{atomic::{AtomicU64, Ordering}, MutexGuard};

#[derive(Deserialize)]
struct Switch { id: String, on: bool }

#[derive(Deserialize)]
struct Connect { id: String, /** Empty: the key that is there stays, and only whose account is meant changes. */ #[serde(default)] key: String, #[serde(default)] extra: String }

#[derive(Deserialize)]
struct Only { id: String }

#[derive(Deserialize)]
struct Ai { provider: ai::Provider, #[serde(default)] model: String, #[serde(default)] address: String, /** Missing: the key that is there stays. */ key: Option<String> }

/// Where a key for the AI service is made, and where the credit it uses is seen and bought.
const AI_PAGE: &str = "platform.claude.com/keys/api-keys";
const AI_CREDIT: &str = "platform.claude.com/spending/billing";

/// The pages Credits leads to. No other address is ever opened from there.
const CREDITS: [&str; 5] = ["game-icons.net", "creativecommons.org/licenses/by/3.0", "github.com/lipis/flag-icons", "www.sronstudio.com", "www.wikidata.org"];

impl<D: Desktop> Api<D> {
    pub(super) fn services(&self, call: &str, body: &[u8]) -> Option<Result<Value, String>> {
        Some(match call {
            "services" => Ok(self.services_now()),
            "service-switch" => read(body).and_then(|s: Switch| self.keep(|c| if let Some(l) = c.link_mut(&s.id) { l.on = s.on; })),
            "service-connect" => read(body).and_then(|c: Connect| self.connect(&c)),
            "service-refresh" => read(body).and_then(|o: Only| self.check_again(&o.id)),
            "forget-driver" => read(body).and_then(|o: Only| if drivers::forget(&o.id) { Ok(self.services_now()) } else { Err("This could not be changed on the disk.".into()) }),
            // the key goes at once; that the service was switched on is remembered
            "service-disconnect" => read(body).and_then(|o: Only| { keys::forget(&o.id); if keys::load(&o.id).is_some() { return Err("Windows did not delete the key. Try again.".into()); } self.keep(|c| if let Some(l) = c.link_mut(&o.id) { *l = Link { on: l.on, ..Link::default() }; }) }),
            "ai-connect" => read(body).and_then(|a: Ai| self.connect_ai(a)),
            "service-page" => read(body).map(|o: Only| { if let Some(p) = match &*o.id { "ai" => Some(AI_PAGE), "ai-credit" => Some(AI_CREDIT), id => online::service(id).map(|s| s.page) } { self.desktop.browse(&format!("https://{p}")); } json!({}) }),
            "credit-page" => read(body).map(|o: Only| { if let Some(p) = CREDITS.iter().find(|p| **p == o.id) { self.desktop.browse(&format!("https://{p}")); } json!({}) }),
            // where a value can be looked up: the person's own page on Steam, else the front page of the service
            "service-site" => read(body).map(|o: Only| {
                if let Some(s) = online::SERVICES.iter().find(|s| s.name == o.id) {
                    let own = Some(self.connections().steam.id.clone()).filter(|id| s.id == "steam" && !id.is_empty() && id.bytes().all(|b| b.is_ascii_digit()));
                    self.desktop.browse(&own.map_or_else(|| format!("https://{}", s.site), |id| format!("https://{}/profiles/{id}/games/?tab=all", s.site)));
                }
                json!({})
            }),
            _ => return None,
        })
    }

    /// As they are in the file now, so that two open windows do not undo each other's accounts. A file that cannot be read says nothing.
    pub(super) fn connections(&self) -> MutexGuard<'_, Connections> {
        let mut now = self.links.lock().unwrap_or_else(|e| e.into_inner());
        if let Some(c) = Connections::read() { *now = c; }
        now
    }

    pub(super) fn keep(&self, change: impl FnOnce(&mut Connections)) -> Result<Value, String> {
        { let mut now = self.connections(); change(&mut now); if !now.save() { return Err("The settings of the online services could not be remembered.".into()); } }
        Ok(self.services_now())
    }

    fn services_now(&self) -> Value {
        // two answers can overtake each other on their way; the interface keeps the one with the higher number
        static TURN: AtomicU64 = AtomicU64::new(1);
        let (owners, profiles) = self.owned();
        let (now, turn) = { let now = self.connections(); (now.clone(), TURN.fetch_add(1, Ordering::Relaxed)) };
        let here = online::steam_here();
        let list: Vec<Value> = online::SERVICES.iter().map(|s| {
            let link = now.link(s.id).cloned().unwrap_or_default();
            let has = keys::load(s.id).is_some();
            let steam = s.id == "steam";
            json!({ "id": s.id, "number": if steam { &*link.id } else { "" }, "doubt": steam && has && doubtful(&link, &here), "here": if steam { here.iter().map(|(id, name)| json!({ "id": id, "name": name })).collect() } else { vec![] }, "name": s.name, "about": s.about, "why": s.why, "steps": s.steps, "page": s.page, "extra": s.extra, "state": online::state(s.id, &link, has, None), "hasKey": has, "account": link.name, "trouble": link.trouble, "use": owners.iter().find(|o| o.0 == s.id).map(|o| o.1.json()),
                "games": registry().games.iter().filter(|g| online::serves(s.id, g)).count() })
        }).collect();
        let a = &now.ai;
        let drivers: Vec<Value> = drivers::all().into_iter().filter_map(|(id, me)| {
            readers::reader(&id)?;
            let games: Vec<&str> = registry().games.iter().filter(|g| g.files.contains(&id)).map(|g| g.name.as_str()).collect();
            Some(json!({ "id": id, "of": if id == "steam-local" { "Steam on this PC".into() } else { games.join(", ") }, "names": me.into_iter().map(|m| if m.name.is_empty() { m.id } else { m.name }).collect::<Vec<_>>() }))
        }).collect();
        json!({ "turn": turn, "services": list, "profiles": profiles, "drivers": drivers, "closed": online::CLOSED.map(|(name, why)| json!({ "name": name, "why": why })),
            "ai": { "state": ai_state(a), "provider": a.provider, "model": a.model(), "address": a.address, "receiver": a.receiver(), "local": a.is_local(), "trouble": a.link.trouble, "page": AI_PAGE, "creditPage": AI_CREDIT, "hasKey": ai_key(a).is_some(), "models": ai::MODELS.map(|(id, name, cost)| json!({ "id": id, "name": name, "cost": cost })) } })
    }

    /// Remembers how the last request to a service went, so that its state can be shown. `key` is the one that was used: when the
    /// person has signed out or taken another one meanwhile, the answer says nothing about how things stand now.
    pub(super) fn service_said(&self, id: &str, key: &str, trouble: Option<&Trouble>) {
        let mut now = self.connections();
        if keys::load(id).map(|k| k.text).unwrap_or_default() != key { return; }
        if let Some(l) = now.link_mut(id) {
            let (text, refused, offline) = (trouble.map(|t| t.text().to_string()).unwrap_or_default(), matches!(trouble, Some(Trouble::Key(_))), matches!(trouble, Some(Trouble::Offline(_))));
            if (&l.trouble, l.refused, l.offline) != (&text, refused, offline) { (l.trouble, l.refused, l.offline) = (text, refused, offline); now.save(); }
        }
    }

    /// Nothing is kept unless the service has accepted the key.
    fn connect(&self, c: &Connect) -> Result<Value, String> {
        let key = clean(&c.key)?;
        let old = self.connections().link(&c.id).cloned().unwrap_or_default();
        if key.is_empty() { return if c.id == "steam" && !c.extra.trim().is_empty() && !old.refused && keys::load(&c.id).is_some() { self.whose_steam(c.extra.trim()) } else { Err("Paste the key first.".into()) }; }
        // only the key is new: the profile that was chosen before still is the one that is meant
        let mut link = online::check(&c.id, key, if c.extra.trim().is_empty() { &old.id } else { &c.extra }).map_err(|t| t.text().to_string())?;
        link.sure = if c.extra.trim().is_empty() { old.sure } else { online::steam::exact(&c.extra) };
        if !keys::save(&c.id, &c.id, key) { return Err("Windows could not store the key safely, so it was not kept.".into()); }
        // another Steam account is another person in Steam's files on this PC too
        if c.id == "steam" && !old.id.is_empty() && old.id != link.id { drivers::forget("steam-local"); }
        // another account is another decision
        link.profile = self.first_owner(&if old.id == link.id { old } else { Link::default() });
        self.keep(|now| if let Some(l) = now.link_mut(&c.id) { *l = link; })
    }

    /// The same key for another Steam account, or the word of the person that the linked one is theirs. The driver stays: this puts
    /// right who was meant.
    fn whose_steam(&self, who: &str) -> Result<Value, String> {
        let (old, key) = self.account("steam")?;
        if who == old.id { return self.keep(|now| now.steam.sure = true); }
        let new = online::check("steam", &key, who).map_err(|t| t.text().to_string())?;
        if new.id != old.id { drivers::forget("steam-local"); }
        self.keep(|now| now.steam = Link { sure: online::steam::exact(who), profile: old.profile, ..new })
    }

    /// Asks a service now whether the key that is stored still works, and whose it is. Everything that was set stays, also when the
    /// key is refused: then only a new one is needed.
    fn check_again(&self, id: &str) -> Result<Value, String> {
        let (key, got) = if id == "ai" {
            let settings = self.connections().ai.clone();
            if matches!(ai_state(&settings), State::Disabled | State::NotConnected) { return Err("Reading with AI is not connected.".into()); }
            let key = ai_key(&settings).unwrap_or_default();
            let got = ai::check(&settings, &key).map(|()| settings.link);
            (key, got)
        } else {
            let (link, key) = self.account(id)?;
            let got = online::check(id, &key, &link.id);
            (key, got)
        };
        self.service_said(id, &key, got.as_ref().err());
        if let Ok(new) = &got { let mut now = self.connections(); if keys::load(id).is_some_and(|k| k.text == key) { if let Some(l) = now.link_mut(id) { (l.name, l.id) = (new.name.clone(), new.id.clone()); now.save(); } } }
        let mut v = self.services_now();
        v["trouble"] = json!(got.err().map(|t| t.json()));
        Ok(v)
    }

    fn connect_ai(&self, a: Ai) -> Result<Value, String> {
        let new = ai::Settings { link: Link { on: true, ..Link::default() }, provider: a.provider, model: a.model.trim().chars().take(120).collect(), address: a.address.trim().chars().take(300).collect() };
        let old = self.connections().ai.clone();
        // a key belongs to one receiver: it never goes along to another
        let same = old.provider == new.provider && old.receiver() == new.receiver();
        let typed = a.key.as_deref().map(clean).transpose()?.map(str::to_string).filter(|k| !k.is_empty());
        // these two are written down and shown
        if typed.as_ref().is_some_and(|k| new.model.contains(k) || new.address.contains(k)) { return Err("The key goes only into its own box.".into()); }
        let key = typed.clone().or_else(|| if same { ai_key(&new) } else { None }).unwrap_or_default();
        if key.is_empty() && new.provider == ai::Provider::Claude { return Err("Paste the key first.".into()); }
        ai::check(&new, &key).map_err(|t| t.text().to_string())?;
        if key.is_empty() { keys::forget("ai"); } else if typed.is_some() && !keys::save("ai", &new.receiver(), &key) { return Err("Windows could not store the key safely, so it was not kept.".into()); }
        self.keep(|now| now.ai = new)
    }

    /// The AI settings with the key, when it is switched on and connected.
    pub(super) fn ai_ready(&self) -> Result<(ai::Settings, String), String> {
        let now = self.connections().ai.clone();
        if !ai_state(&now).linked() { return Err("Reading with AI is not connected.".into()); }
        let key = ai_key(&now).unwrap_or_default();
        Ok((now, key))
    }
}

/// Whether a stranger's account can be linked: a bare name was typed, and nobody of that account is signed in to Steam on this PC.
fn doubtful(link: &Link, here: &[(String, String)]) -> bool { !link.id.is_empty() && !link.sure && !here.iter().any(|(id, _)| *id == link.id) }

/// A key as it was pasted, without the space around it. Anything that cannot be one is not sent anywhere.
fn clean(key: &str) -> Result<&str, String> {
    let key = key.trim();
    if key.len() > 1000 || !key.bytes().all(|b| b.is_ascii_graphic()) { return Err("This does not look like a key. Paste only the key itself, without spaces or line breaks.".into()); }
    Ok(key)
}

/// The key, if it was given for the receiver the settings name now. Settings files travel between PCs and can be damaged.
fn ai_key(a: &ai::Settings) -> Option<String> { keys::load("ai").filter(|k| k.receiver == a.receiver()).map(|k| k.text) }

/// A program at an address of the person's own may work without a key; whether it was ever tried shows in its model.
fn ai_state(a: &ai::Settings) -> State {
    let ready = ai_key(a).is_some() || (a.provider == ai::Provider::Compatible && !a.address.is_empty() && !a.model.is_empty());
    online::state("ai", &a.link, ready, None)
}
