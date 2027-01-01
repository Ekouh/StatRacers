//! Which driver a linked account is used for. An account belongs to one profile, and nothing it says ever goes to another one.
//! With a single profile there is nothing to ask. With several the person says it once, and it holds until they choose another
//! driver or sign out.
use super::{read, Api, Desktop};
use crate::{online::{keys, Link, SERVICES}, storage::profiles::{self, same}};
use serde::Deserialize;
use serde_json::{json, Value};
use std::path::{Path, PathBuf};

/// Before a card has a file of its own, this stands in place of its path. It means nothing once the card is gone.
pub const UNSAVED: &str = "card:";

#[derive(Deserialize)]
struct Use { ids: Vec<String>, /** One of the marks that came with `services`. */ profile: String }

#[derive(Clone, Debug, PartialEq)]
pub(super) enum Owner { /** The driver on screen. */ Here, /** Another one: the name, and the file. */ Other(String, String), Nobody }

/// One driver an account can be used for.
#[derive(Clone, Debug)]
pub(super) struct Driver { pub mark: String, pub name: String, pub file: Option<PathBuf>, pub here: bool, /** The empty card a start begins with. Nobody has said yet that it is a driver. */ pub fresh: bool }

impl Owner {
    pub(super) fn json(&self) -> Value { match self { Self::Here => json!({ "state": "here", "name": "" }), Self::Other(name, file) => json!({ "state": "other", "name": name, "file": file, "mark": file }), Self::Nobody => json!({ "state": "none", "name": "" }) } }
}

impl Driver { fn json(&self) -> Value { json!({ "mark": self.mark, "name": self.name, "file": self.file, "here": self.here, "fresh": self.fresh }) } }

fn owner(link: &Link, drivers: &[Driver]) -> Owner {
    let is = |d: &&Driver| if link.profile.starts_with(UNSAVED) { d.mark == link.profile } else { same(Path::new(&d.mark), Path::new(&link.profile)) };
    if link.profile.is_empty() { return Owner::Nobody; }
    match drivers.iter().find(is) {
        Some(d) if d.here => Owner::Here,
        Some(d) => Owner::Other(d.name.clone(), d.mark.clone()),
        // not among those that are known, but still on the disk: it is someone's
        None if !link.profile.starts_with(UNSAVED) && profiles::there(Path::new(&link.profile)) => Owner::Other(Path::new(&link.profile).file_stem().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default(), link.profile.clone()),
        None => Owner::Nobody,
    }
}

/// The driver, if there is no choice.
fn only(drivers: &[Driver]) -> Option<&Driver> { let mut real = drivers.iter().filter(|d| !d.fresh); real.next().filter(|_| real.next().is_none()) }

impl<D: Desktop> Api<D> {
    pub(super) fn owners(&self, call: &str, body: &[u8]) -> Option<Result<Value, String>> {
        Some(match call {
            "service-use" => read(body).and_then(|u: Use| {
                if !self.drivers().iter().any(|d| d.mark == u.profile) { return Err("This driver is not there any more.".into()); }
                self.keep(|c| for id in &u.ids { if let Some(l) = c.link_mut(id) { l.profile.clone_from(&u.profile); } })
            }),
            _ => return None,
        })
    }

    /// Every driver there is, the one on screen first.
    pub(super) fn drivers(&self) -> Vec<Driver> {
        let (mark, file, name, dirty) = { let now = self.session(); (now.mark(), now.file.clone(), now.profile.name.trim().to_string(), now.dirty()) };
        let known = profiles::all(file.as_deref());
        let mut list = vec![Driver { mark, name, fresh: file.is_none() && !dirty, file: file.clone(), here: true }];
        list.extend(known.into_iter().filter(|k| file.as_ref().is_none_or(|f| !same(f, &k.path))).map(|k| Driver { mark: k.path.to_string_lossy().into_owned(), name: k.name, file: Some(k.path), here: false, fresh: false }));
        list
    }

    /// How each account stands towards the driver on screen, and who else there is. The only profile gets what has no owner yet; a
    /// card that was not saved so far may be thrown away, so it gets nothing by itself.
    pub(super) fn owned(&self) -> (Vec<(&'static str, Owner)>, Vec<Value>) {
        let drivers = self.drivers();
        let mut now = self.connections();
        if let Some(only) = only(&drivers) { if only.file.is_some() {
            let mut any = false;
            for s in &SERVICES { if let Some(l) = now.link_mut(s.id) { if owner(l, &drivers) == Owner::Nobody && keys::load(s.id).is_some() { l.profile.clone_from(&only.mark); any = true; } } }
            if any { now.save(); }
        } }
        (SERVICES.iter().map(|s| (s.id, now.link(s.id).map_or(Owner::Nobody, |l| owner(l, &drivers)))).collect(), drivers.iter().map(Driver::json).collect())
    }

    /// Whose an account becomes that was just connected: the one it had, or the only one there is. With several the person is asked.
    pub(super) fn first_owner(&self, old: &Link) -> String {
        let drivers = self.drivers();
        if owner(old, &drivers) != Owner::Nobody { return old.profile.clone(); }
        // a person who has no driver at all begins with the card on screen
        only(&drivers).or_else(|| drivers.first().filter(|_| drivers.len() == 1)).map(|d| d.mark.clone()).unwrap_or_default()
    }

    /// The account, if it is used for the driver on screen. For anyone else it is never asked.
    pub(super) fn mine(&self, id: &str) -> Result<(Link, String), String> {
        let (link, key) = self.account(id)?;
        if !link.profile.is_empty() && link.profile == self.session().mark() { return Ok((link, key)); }
        match owner(&link, &self.drivers()) {
            Owner::Here => Ok((link, key)),
            Owner::Other(name, _) => Err(format!("This account is used for {}. Choose the driver under its logo first.", if name.is_empty() { "another driver" } else { &name })),
            Owner::Nobody => Err("Choose first which driver this account is used for. Click its logo.".into()),
        }
    }

    /// A card got its file: what belonged to the card belongs to the file from now on.
    pub(super) fn moved(&self, was: &str, now: &Path) {
        if !was.starts_with(UNSAVED) { return; }
        let mut links = self.connections();
        let mut any = false;
        for s in &SERVICES { if let Some(l) = links.link_mut(s.id) { if l.profile == was { l.profile = now.to_string_lossy().into_owned(); any = true; } } }
        if any { links.save(); }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_account_belongs_to_one_driver_or_to_nobody() {
        let d = |mark: &str, name: &str, here| Driver { mark: mark.into(), name: name.into(), file: None, here, fresh: false };
        let of = |profile: &str, drivers: &[Driver]| owner(&Link { profile: profile.into(), ..Link::default() }, drivers);
        let (zoe, max) = (d(r"C:\d\Zoe.txt", "Zoe", true), d(r"C:\d\Max.txt", "Max", false));
        let both = [zoe, max];
        assert_eq!((of("", &both), of(r"c:/D/zoe.TXT", &both), of(r"C:\d\Max.txt", &both)), (Owner::Nobody, Owner::Here, Owner::Other("Max".into(), r"C:\d\Max.txt".into())));
        // a file that is gone, and a card that was never saved
        assert_eq!((of(r"C:\nobody\is\here.txt", &both), of("card:1-0", &both)), (Owner::Nobody, Owner::Nobody));
        assert_eq!((of("card:1-0", &[d("card:1-0", "New", true)]), of("card:1-0", &[d("card:1-1", "New", true)])), (Owner::Here, Owner::Nobody));
        // unknown here, but still someone's
        let there = std::env::current_exe().unwrap();
        assert!(matches!(of(&there.to_string_lossy(), &both), Owner::Other(n, _) if !n.is_empty()));
    }
}
