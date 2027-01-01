//! One open card: what is on screen, where it was saved, and what still has to be saved.
use crate::model::{catalog::STATS, look::{Look, View}, profile::Profile, racer::Racer, ratings::{levels, ratings}};
use crate::{api::UNSAVED, storage};
use serde::Serialize;
use std::{path::{Path, PathBuf}, time::{SystemTime, UNIX_EPOCH}};

pub struct Session {
    pub profile: Profile,
    pub view: View,
    /// The driver's games, from the file beside the profile.
    pub racer: Racer,
    pub file: Option<PathBuf>,
    look: Look,
    look_unsaved: bool,
    /// The card as it was last saved, opened or started.
    kept: (Profile, Racer),
    /// What the files held then, to notice when another program changes them.
    pub prints: Prints,
    /// Which card this is. Another one may be on screen when a slow save ends.
    pub card: u64,
    /// When this program started, so that a card without a file is told apart from those of every other start.
    born: u128,
}

/// Marks of the profile and of the file with its games.
#[derive(Clone, Copy, Default, PartialEq)]
pub struct Prints { profile: Option<u64>, games: Option<u64>, /** The file with the games was there, but could not be used. It is never replaced. */ pub unread: bool }

/// A profile that was read, with the games beside it.
pub struct Loaded { profile: Profile, racer: Racer, prints: Prints, /** For a file from before 2.2.5: what it says about those of the nine that are still there. */ pub carried: Option<Vec<(&'static str, u8)>>, /** The same file: how many of the new ones its games have set. */ pub by_games: usize }

impl Loaded { /** The driver it is about. */ pub fn name(&self) -> String { self.profile.name.clone() } }

/// The file with the driver's games: `Lily.games.json` beside `Lily.txt`.
pub fn companion(profile: &Path) -> PathBuf { profile.with_extension("games.json") }

/// What the interface needs after the card on screen was replaced or saved.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Shown { pub profile: Profile, pub view: View, pub racer: Racer, pub file: Option<PathBuf>, pub dirty: bool, pub notes: Vec<String> }

impl Session {
    pub fn start() -> Self {
        let mut look = Look::new(&storage::read_settings("look.txt", false, |t| Some(t.to_string())).unwrap_or_default());
        let (profile, view) = look.card();
        Self { kept: (profile.clone(), Racer::default()), profile, view, racer: Racer::default(), file: None, prints: Prints::default(), card: 0, born: SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_nanos()), look, look_unsaved: false }
    }

    /// What an account that belongs to this driver is marked with: the file, or this very card while it has none.
    pub fn mark(&self) -> String { self.file.as_ref().map_or_else(|| format!("{UNSAVED}{:x}-{}", self.born, self.card), |f| f.to_string_lossy().into_owned()) }

    pub fn shown(&self, notes: Vec<String>) -> Shown { Shown { profile: self.profile.clone(), view: self.view, racer: self.racer.clone(), file: self.file.clone(), dirty: self.dirty(), notes } }

    /// A new card in the chosen look. The view stays as it was chosen too.
    pub fn new_card(&mut self) {
        (self.profile, self.view) = self.look.card();
        self.racer = Racer::default();
        self.kept = (self.profile.clone(), Racer::default());
        self.file = None;
        self.prints = Prints::default();
        self.card += 1;
    }

    /// Reads a profile without touching the card. A slow or missing network drive then holds up nothing else.
    /// `may_visit` decides whether a picture may be looked for where the profile says it is.
    pub fn read(path: &Path, may_visit: impl Fn(&Path) -> bool) -> Result<(Loaded, Vec<String>), String> {
        let games = companion(path);
        let mut prints = Prints { profile: storage::print(path), ..Prints::default() };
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
        let racer = match read_games(&games) {
            Ok((racer, print)) => { prints.games = print; racer }
            Err(e) => { prints.unread = true; notes.push(format!("The games of this driver were not loaded: {e}. The file stays as it is: {}", games.display())); Racer::default() }
        };
        let (mut carried, mut by_games) = (Profile::carried_over(&text), 0);
        // where the games were in charge of the former nine they are of the new ones, so an old card gets their numbers at once. Later
        // files are only opened: what stands there was worked out when it was saved
        if let Some(came) = &mut carried {
            let all = ratings(&racer);
            if let Some(now) = levels(&racer, &all) {
                p.level = now;
                let set = |i: usize| all[i].value.is_some() && !racer.nine.fixed.contains(&i);
                *came = STATS.iter().enumerate().filter(|(i, _)| !set(*i)).filter_map(|(i, s)| Some((*s, now[i]?))).collect();
                by_games = (0..STATS.len()).filter(|i| set(*i)).count();
            }
        }
        Ok((Loaded { profile: p, racer, prints, carried, by_games }, notes))
    }

    /// Puts a profile that was just read from `path` on the card.
    pub fn opened(&mut self, path: PathBuf, Loaded { profile, racer, prints, .. }: Loaded) {
        self.look.skip(&profile, self.view);
        self.saved(path, &profile, &racer, prints);
        (self.profile, self.racer) = (profile, racer);
        self.card += 1;
    }

    /// Whether one of the two files is no longer what it was when it was read or written here.
    pub fn changed_outside(file: &Path, was: Prints) -> bool {
        let differs = |f: &Path, was: Option<u64>| storage::print(f).is_some_and(|p| Some(p) != was);
        differs(file, was.profile) || (!was.unread && differs(&companion(file), was.games))
    }

    /// Writes the profile and the games. The games go first: if one of the two fails, both files are as they were.
    /// A driver without games gets no second file. One that cannot be understood, or that could not be read when the profile
    /// was opened (`unread`), is moved aside and never overwritten; its new name comes back.
    pub fn write(path: &Path, profile: &Profile, racer: &Racer, unread: bool) -> Result<(Prints, Option<PathBuf>), String> {
        let games = companion(path);
        let before = storage::read_if_there(&games);
        let there = !matches!(before, Ok(None));
        let strange = there && (unread || read_games(&games).is_err());
        let mut prints = Prints { profile: None, games: before.as_ref().ok().and_then(Option::as_ref).map(|b| storage::print_of(b)), unread: strange };
        let (mut aside, mut written) = (None, false);
        if !racer.is_empty() || (there && !strange) {
            if strange {
                let free = (1..1000).map(|n| path.with_extension(format!("games.unreadable{}.json", if n > 1 { format!("-{n}") } else { String::new() }))).find(|f| !f.exists()).ok_or("the old file with the games is in the way")?;
                std::fs::rename(&games, &free).map_err(|e| format!("the file with the games could not be moved aside, because {}", storage::plain(&e)))?;
                aside = Some(free);
            }
            let text = racer.to_text();
            if let Err(e) = storage::write_safely(&games, text.as_bytes()) {
                if let Some(a) = &aside { let _ = std::fs::rename(a, &games); }
                return Err(e);
            }
            written = true;
            prints = Prints { games: Some(storage::print_of(text.as_bytes())), ..Prints::default() };
        }
        let text = profile.to_text();
        if let Err(e) = storage::write_safely(path, text.as_bytes()) {
            // the games of one saving and the profile of another would not belong together
            if written {
                match (&aside, before) {
                    (Some(a), _) => { let _ = std::fs::rename(a, &games); }
                    (None, Ok(Some(old))) => { let _ = storage::write_safely(&games, &old); }
                    _ => { let _ = std::fs::remove_file(&games); }
                }
            }
            return Err(e);
        }
        prints.profile = Some(storage::print_of(text.as_bytes()));
        Ok((prints, aside))
    }

    /// This is now what `path` holds. What is on screen may have changed while it was written.
    pub fn saved(&mut self, path: PathBuf, profile: &Profile, racer: &Racer, prints: Prints) {
        self.prints = prints;
        self.kept = (profile.clone(), racer.clone());
        self.file = Some(path);
    }

    /// Takes over what the interface shows, and remembers the look if the person changed it.
    pub fn sync(&mut self, profile: Profile, view: View, racer: Option<Racer>) {
        self.profile = profile.tidy();
        if let Some(r) = racer { self.racer = r.tidy(); }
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
        let (now, kept) = (self.profile.to_text(), self.kept.0.to_text());
        self.racer != self.kept.1 || if self.file.is_some() { now != kept } else { self.profile.with_look_of(&self.kept.0).to_text() != kept }
    }
}

/// The games beside a profile and the mark of their file; no file is no games.
fn read_games(file: &Path) -> Result<(Racer, Option<u64>), String> {
    let Some(bytes) = storage::read_if_there(file)? else { return Ok((Racer::default(), None)) };
    let print = storage::print_of(&bytes);
    Ok((Racer::from_text(&storage::own_text(bytes)?)?, Some(print)))
}
