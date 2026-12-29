//! One open card: what is on screen, where it was saved, and what still has to be saved.
use crate::model::{look::{Look, View}, profile::Profile};
use crate::storage;
use serde::Serialize;
use std::path::{Path, PathBuf};

pub struct Session {
    pub profile: Profile,
    pub view: View,
    pub file: Option<PathBuf>,
    look: Look,
    look_unsaved: bool,
    /// The card as it was last saved, opened or started.
    kept: Profile,
    /// What the open file held then, to notice when another program changes it.
    pub print: Option<u64>,
}

/// What the interface needs after the card on screen was replaced or saved.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Shown { pub profile: Profile, pub view: View, pub file: Option<PathBuf>, pub dirty: bool, pub notes: Vec<String> }

impl Session {
    pub fn start() -> Self {
        let mut look = Look::new(&storage::read_settings("look.txt", false, |t| Some(t.to_string())).unwrap_or_default());
        let (profile, view) = look.card();
        Self { kept: profile.clone(), profile, view, file: None, print: None, look, look_unsaved: false }
    }

    pub fn shown(&self, notes: Vec<String>) -> Shown { Shown { profile: self.profile.clone(), view: self.view, file: self.file.clone(), dirty: self.dirty(), notes } }

    /// A new card in the chosen look. The view stays as it was chosen too.
    pub fn new_card(&mut self) {
        (self.profile, self.view) = self.look.card();
        self.kept = self.profile.clone();
        self.file = None;
    }

    /// Reads a profile without touching the card. A slow or missing network drive then holds up nothing else.
    /// `may_visit` decides whether a picture may be looked for where the profile says it is.
    pub fn read(path: &Path, may_visit: impl Fn(&Path) -> bool) -> Result<(Profile, Vec<String>), String> {
        let text = storage::read_text(path)?;
        if !Profile::is_profile(&text) { return Err("it is not a StatRacers profile".into()); }
        let (mut p, mut notes) = Profile::from_text(&text);
        for (what, picture) in [("portrait", &mut p.portrait), ("team logo", &mut p.logo)] {
            if picture.is_empty() { continue; }
            let visit = may_visit(Path::new(picture.as_str()));
            match if visit { storage::find_picture(picture, Some(path)) } else { storage::find_beside(Path::new(picture.as_str()), Some(path)) } {
                Some(f) => *picture = f.to_string_lossy().into_owned(),
                None if !visit => notes.push(format!("The {what} was not loaded. It is on another computer: {picture}")),
                None => notes.push(format!("The {what} is missing. It was at {picture}")),
            }
        }
        Ok((p, notes))
    }

    /// Puts a profile that was just read from `path` on the card.
    pub fn opened(&mut self, path: PathBuf, print: Option<u64>, profile: Profile) {
        self.look.skip(&profile, self.view);
        self.saved(path, print, profile);
    }

    /// `profile` is now what `path` holds.
    pub fn saved(&mut self, path: PathBuf, print: Option<u64>, profile: Profile) {
        self.print = print;
        self.kept = profile.clone();
        self.profile = profile;
        self.file = Some(path);
    }

    /// Takes over what the interface shows, and remembers the look if the person changed it.
    pub fn sync(&mut self, profile: Profile, view: View) {
        self.profile = profile.tidy();
        self.view = view;
        self.look_unsaved |= self.look.note(&self.profile, self.view);
        self.keep_look();
    }

    pub fn keep_look(&mut self) {
        if self.look_unsaved { self.look_unsaved = !storage::write_settings("look.txt", &self.look.to_text()); }
    }

    /// Whether closing now would lose something. On a card that was never saved, changing only the look loses nothing,
    /// because the look is remembered anyway.
    pub fn dirty(&self) -> bool {
        let now = self.profile.to_text();
        if self.file.is_some() { now != self.kept.to_text() } else { self.profile.with_look_of(&self.kept).to_text() != self.kept.to_text() }
    }
}
