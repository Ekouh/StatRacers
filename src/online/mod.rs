//! Optional online services. Each one can be switched off, needs a key the person enters themselves, and only delivers
//! findings for the review, like every other source. Nothing else in the program depends on this folder.
pub mod ai;
pub mod garage61;
pub mod github;
pub mod http;
pub mod keys;
#[cfg(windows)]
mod second;
pub mod steam;
pub mod xbox;

use crate::{import::{Finding, Haul}, model::{games::{registry, Game}, racer::{Origin, Source}}, storage};
use serde::{Deserialize, Serialize};

/// What can go wrong, as far as it makes a difference for the person.
#[derive(Clone, Debug, PartialEq)]
pub enum Trouble { /** The key is wrong, has run out or may not do this. */ Key(String), Offline(String), /** Too many requests, and how many seconds to wait when the service says so. */ Wait(String, Option<u32>), Other(String) }

impl Trouble {
    pub fn text(&self) -> &str { match self { Self::Key(t) | Self::Offline(t) | Self::Wait(t, _) | Self::Other(t) => t } }
    /// The same for the interface, which stops, waits or goes on with the next game.
    pub fn json(&self) -> serde_json::Value { serde_json::json!({ "kind": match self { Self::Key(_) => "key", Self::Offline(_) => "offline", Self::Wait(..) => "wait", Self::Other(_) => "other" }, "text": self.text(), "wait": match self { Self::Wait(_, w) => *w, _ => None } }) }
    /// The usual meaning of a refusal. Services write their own words into answers; those are not repeated, because they can hold anything.
    pub fn of(a: &http::Answer) -> Self {
        match a.status {
            401 | 403 => Self::Key("The key was not accepted. It may be mistyped, have run out, or lack a permission.".into()),
            402 => Self::Other("The account has no credit left for this.".into()),
            404 => Self::Other("The service has nothing about this.".into()),
            413 => Self::Other("The service was sent too much at once.".into()),
            429 => Self::Wait(match a.wait { Some(w) if w >= 120 => format!("The service asks to wait {} minutes before the next try.", w.div_ceil(60)), Some(w) => format!("The service asks to wait {w} seconds before the next try."), None => "The service asks to wait a while before the next try.".into() }, a.wait),
            300..=399 => Self::Other("The service answered from another address. That is not followed, to keep the key safe.".into()),
            500..=599 => Self::Offline("The service has a problem of its own. Try again later.".into()),
            s => Self::Other(format!("The service refused the request ({s}).")),
        }
    }
}

pub struct Service {
    pub id: &'static str,
    pub name: &'static str,
    /// What it brings, and what is sent there.
    pub about: &'static str,
    /// Why there is no direct sign-in.
    pub why: &'static str,
    /// How to get a key, in steps.
    pub steps: &'static [&'static str],
    /// The page where the key is made. It opens in the person's own browser, and only when they ask for it.
    pub page: &'static str,
    /** Its own site, for looking a value up. */
    pub site: &'static str,
    /// Something needed besides the key, such as the name of the profile.
    pub extra: Option<&'static str>,
    /// Where a game has to be played for the service to know it.
    pub platforms: &'static [&'static str],
}

pub const SERVICES: [Service; 3] = [
    Service { id: "garage61", name: "Garage 61", about: "For iRacing: your iRating and Safety Rating, laps, clean laps and time on track. StatRacers only reads, and only your own data.",
        why: "A key is needed because Garage 61 only lets programs sign you in that are registered there.",
        steps: &["Sign in on garage61.net.", "Open the page below and create an application there. That is Garage 61's word for a program that may read your data. Allow it to read driving data.", "Copy the personal token, a long line of letters and digits, and paste it here."], page: "garage61.net/developer/applications", site: "garage61.net", extra: None, platforms: &["PC"] },
    Service { id: "steam", name: "Steam", about: "For every game you own on Steam: time played and achievements. Your profile's game details have to be public, or the key has to be your own.",
        why: "A key is needed because Steam's own sign-in shows other programs no time played.",
        steps: &["Sign in on Steam in your browser.", "Open the page below. Steam asks for a domain name: type the word localhost there.", "Copy the key and paste it here."], page: "steamcommunity.com/dev/apikey", site: "steamcommunity.com", extra: Some("Address or number of your Steam profile"), platforms: &["PC"] },
    Service { id: "xbox", name: "Xbox (through OpenXBL)", about: "For games on Xbox: time played and achievements. Races and wins cannot be had this way. OpenXBL is a private company, not Microsoft. You sign in there with your Microsoft account, and it then has access to your Xbox account. Its key could also write messages and change friends; StatRacers only reads. Microsoft's rules do not allow access by programs it has not authorized, and we could not find out whether OpenXBL is. So this is your own decision.",
        why: "A key is needed because Microsoft offers no direct way for a program like this one.",
        steps: &["Open the page below and sign in with your Microsoft account. OpenXBL also asks for a phone number.", "Copy your own key there and paste it here. Never give it to anyone.", "If you no longer want it, sign out here and delete the key on xbl.io too."], page: "xbl.io", site: "xbl.io", extra: None, platforms: &["Xbox", "PC"] },
];

/// Services many people ask for that cannot be connected, and why.
pub const CLOSED: [(&str, &str); 3] = [
    ("PlayStation", "Sony gives other programs no official access to trophies or time played. The known detours need your sign-in, and Sony's rules forbid them. Use a screenshot, or type the values."),
    ("SimGrid", "Gives access only to organizers of a community, not to single drivers. Type your results, or import them from a table."),
    ("iRacing itself", "Hands out no new access to other programs at the moment. Use Garage 61, or a results file downloaded from the iRacing site."),
];

pub fn service(id: &str) -> Option<&'static Service> { SERVICES.iter().find(|s| s.id == id) }

/// What is remembered about a service, in `connections.json`. The key is never in here.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Link { pub on: bool, /** The name the service knows the person by. */ pub name: String, /** The person's number there. */ pub id: String, /** What the last try said: "" is fine, otherwise the trouble. */ pub trouble: String, /** The trouble was the key. */ pub refused: bool, /** It could not be reached. */ pub offline: bool, /** The driver profile the account is used for: the path of its file. */ pub profile: String, /** The person said, or it is plain, that this account is theirs. Only Steam leaves it open: there anyone's name can be typed. */ pub sure: bool }

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Connections { pub garage61: Link, pub steam: Link, pub xbox: Link, pub ai: ai::Settings }

const FILE: &str = "connections.json";

impl Connections {
    /// Nothing when there is no file, or none that can be read.
    pub fn read() -> Option<Self> { storage::read_settings(FILE, false, |t| serde_json::from_str(t).ok()) }
    pub fn load() -> Self { Self::read().unwrap_or_default() }
    pub fn save(&self) -> bool { serde_json::to_string_pretty(self).is_ok_and(|t| storage::write_settings(FILE, &t)) }
    pub fn link(&self, id: &str) -> Option<&Link> { match id { "garage61" => Some(&self.garage61), "steam" => Some(&self.steam), "xbox" => Some(&self.xbox), "ai" => Some(&self.ai.link), _ => None } }
    pub fn link_mut(&mut self, id: &str) -> Option<&mut Link> { match id { "garage61" => Some(&mut self.garage61), "steam" => Some(&mut self.steam), "xbox" => Some(&mut self.xbox), "ai" => Some(&mut self.ai.link), _ => None } }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum State { Disabled, NotConnected, Connected, KeyNeeded, NotForThisGame, Offline, Trouble }

impl State {
    /// There is a key that was not refused, so asking is worth a try.
    pub fn linked(self) -> bool { matches!(self, Self::Connected | Self::Offline | Self::Trouble) }
}

/// `game` is empty in the settings, where no game is meant.
pub fn state(id: &str, link: &Link, has_key: bool, game: Option<&Game>) -> State {
    if !link.on { return State::Disabled; }
    if game.is_some_and(|g| !serves(id, g)) { return State::NotForThisGame; }
    // these two have to be told whose values are meant; without that a key is of no use
    if !has_key || (link.id.is_empty() && matches!(id, "steam" | "xbox")) { return State::NotConnected; }
    if link.refused { return State::KeyNeeded; }
    if !link.trouble.is_empty() { return if link.offline { State::Offline } else { State::Trouble }; }
    State::Connected
}

/// Whether a service knows this game.
pub fn serves(id: &str, game: &Game) -> bool { game.services.iter().any(|s| s == id) || (id == "steam" && game.steam.is_some()) || (id == "xbox" && on_xbox(game)) || id == "ai" }

/// Played on an Xbox that keeps achievements, and to be told apart there: by its number, or by a name no other game has.
fn on_xbox(g: &Game) -> bool { (!g.xbox.is_empty() || xbox::alone(g)) && g.platforms.iter().any(|p| p == "Xbox") && g.stat("achievements").is_some_and(|s| s.platforms.is_empty() || s.platforms.iter().any(|p| p == "Xbox")) }

static STANDIN: std::sync::OnceLock<String> = std::sync::OnceLock::new();

/// Sends everything meant for the services to a stand-in on this PC, for the tests. The released program never calls this.
pub fn stand_in(address: &str) { if address.starts_with("http://127.0.0.1:") { let _ = STANDIN.set(address.into()); } }

/// While there is a stand-in, it is told which page a browser would have opened, and none opens.
pub fn told_stand_in(page: &str) -> bool { STANDIN.get().map(|a| http::get(&format!("{a}/browser?page={}", http::escape(page)), &[])).is_some() }

fn base(id: &str, real: &str) -> String { STANDIN.get().map_or_else(|| real.into(), |a| format!("{a}/{id}")) }

/// Who is signed in to Steam on this PC. Beside a stand-in there is a Steam folder of its own, so that no test links a real person.
pub fn steam_here() -> Vec<(String, String)> {
    let steam = if STANDIN.get().is_some() { storage::settings_file("steam") } else { storage::folders::steam() };
    steam.map(|s| storage::folders::steam_users(&s)).unwrap_or_default()
}

/// Tries the key and says who it belongs to.
pub fn check(id: &str, key: &str, extra: &str) -> Result<Link, Trouble> {
    let (name, id) = match id { "garage61" => garage61::who(key)?, "steam" => steam::who(key, extra)?, "xbox" => xbox::who(key)?, _ => return Err(Trouble::Other("This service is not known.".into())) };
    // names are written by whoever has the account: one short line, and nothing that turns the letters around
    let name: String = name.chars().filter(|c| !c.is_control() && !matches!(c, '\u{200e}' | '\u{200f}' | '\u{202a}'..='\u{202e}' | '\u{2066}'..='\u{2069}')).take(40).collect();
    Ok(Link { on: true, name, id, ..Link::default() })
}

/// What a service had about one game: values, notes, and what kept it from being everything although something came.
pub type Part = (Vec<Finding>, Vec<String>, Option<Trouble>);

/// `shelf` holds a list that is the same for every game. Who asks about many games in a row keeps it for all of them, because
/// some services count every request.
pub fn fetch(id: &str, key: &str, link: &Link, game: &Game, shelf: &mut Option<serde_json::Value>) -> Result<(Haul, Option<Trouble>), Trouble> {
    if !serves(id, game) { return Err(Trouble::Other(format!("This service does not know {}.", game.name))); }
    let (findings, notes, short) = match id { "garage61" => garage61::fetch(key, game)?, "steam" => steam::fetch(key, &link.id, game, shelf)?, "xbox" => xbox::fetch(key, &link.id, game, shelf)?, _ => return Err(Trouble::Other("This service is not known.".into())) };
    Ok((Haul { source: Source { kind: Origin::Service, name: service(id).map(|s| s.name.to_string()).unwrap_or_default() }, findings, notes, checked: true, ..Haul::default() }, short))
}

/// A racing game in someone's account that StatRacers knows too.
pub struct Owned { pub game: &'static Game, /** Where it is played, as far as the service says. */ pub platform: &'static str, /** False: it was never started, so there is nothing to bring. */ pub played: bool }

/// Everything StatRacers can use of what an account holds.
pub struct Library { pub games: Vec<Owned>, /** How many other games there are. The services do not say which of them are racing games. */ pub others: usize }

/// The games of an account, in one request at most. `shelf` as with `fetch`: whoever asks about each of them next needs no new list.
pub fn library(id: &str, key: &str, link: &Link, shelf: &mut Option<serde_json::Value>) -> Result<Library, Trouble> {
    match id {
        // it only knows iRacing
        "garage61" => Ok(Library { games: registry().games.iter().filter(|g| serves(id, g)).map(|game| Owned { game, platform: "PC", played: true }).collect(), others: 0 }),
        "steam" => steam::library(key, &link.id, shelf),
        "xbox" => xbox::library(key, shelf),
        _ => Err(Trouble::Other("This service is not known.".into())),
    }
}

fn json(a: &http::Answer) -> Result<serde_json::Value, Trouble> {
    if a.status != 200 { return Err(Trouble::of(a)); }
    serde_json::from_str(&a.text).map_err(|_| Trouble::Other("The answer was not understood.".into()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_state_can_be_told_apart() {
        let (iracing, gt7) = (registry().game("iracing"), registry().game("gran-turismo-7"));
        let link = Link { on: true, ..Link::default() };
        assert_eq!(state("garage61", &Link::default(), true, iracing), State::Disabled);
        assert_eq!(state("garage61", &link, false, iracing), State::NotConnected);
        assert_eq!(state("garage61", &link, true, iracing), State::Connected);
        assert_eq!(state("garage61", &link, true, gt7), State::NotForThisGame);
        assert_eq!(state("garage61", &Link { refused: true, trouble: "x".into(), ..link.clone() }, true, iracing), State::KeyNeeded);
        assert_eq!(state("garage61", &Link { trouble: "x".into(), ..link.clone() }, true, iracing), State::Trouble);
        assert_eq!(state("garage61", &Link { trouble: "x".into(), offline: true, ..link }, true, iracing), State::Offline);
        // the settings were lost, but Windows still has the key
        let link = Link { on: true, ..Link::default() };
        assert_eq!((state("steam", &link, true, None), state("xbox", &link, true, None)), (State::NotConnected, State::NotConnected));
        assert_eq!(state("xbox", &Link { id: "1".into(), ..link }, true, registry().game("forza-horizon-5")), State::Connected);
        assert!(!Connections::default().xbox.on && !Connections::default().steam.on && !Connections::default().ai.link.on, "nothing goes online before the person says so");
    }

    #[test]
    fn the_game_list_names_only_services_that_exist() { for g in &registry().games { for s in &g.services { assert!(service(s).is_some(), "{}: {s}", g.id); } } }
}
