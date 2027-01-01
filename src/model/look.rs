//! The look a new card starts with. The very first launch shows the Default Card (`Profile::default`, Info Card, 2D).
//! After that StatRacers opens with the view, colours, glow, background and font the person chose last.
//! Opening a profile shows that profile's look without changing the choice. Driver details are never kept here.
use super::{catalog, profile::Profile};
use serde::{Deserialize, Serialize};

const HEAD: &str = "# Look of a new card in StatRacers. Delete this file to go back to the Default Card.\n";

/// Which card is on screen, and how.
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct View { pub trading: bool, pub three_d: bool }

/// The settings of a card that are a matter of taste, in the order of `look.txt`.
type Lines = [String; 10];
const KEYS: [&str; 10] = ["Card", "Style", "Primary Colour", "Secondary Colour", "Glow Colour", "Glow", "Background", "Italic Font", "Glow X", "Glow Y"];

fn lines(p: &Profile, v: View) -> Lines {
    [if v.trading { "Trading" } else { "Info" }.into(), if v.three_d { "3D" } else { "2D" }.into(), p.primary.clone(), p.secondary.clone(),
        p.glow_colour.clone(), p.glow.to_string(), p.background.clone(), if p.italic { "On" } else { "Off" }.into(), p.glow_x.to_string(), p.glow_y.to_string()]
}

/// `#RGB` or `#RRGGBB`, with a transparency at the end if someone wrote one.
pub fn is_hex(v: &str) -> bool { v.strip_prefix('#').is_some_and(|h| [3, 4, 6, 8].contains(&h.len()) && h.bytes().all(|b| b.is_ascii_hexdigit())) }

/// A place on the card, from 0 to 1.
fn share(v: &str) -> Option<f32> { v.parse().ok().filter(|n| (0.0..=1.0).contains(n)) }

/// Puts settings on a card. Lines that are missing or make no sense leave it as it is.
fn apply(text: &str, p: &mut Profile, view: &mut View) {
    for (k, v) in text.trim_start_matches('\u{feff}').lines().filter_map(|l| l.split_once('=')) {
        let v = v.trim();
        match k.trim() {
            "Card" => view.trading = v == "Trading",
            "Style" => view.three_d = v == "3D",
            "Primary Colour" if is_hex(v) => p.primary = v.into(),
            "Secondary Colour" if is_hex(v) => p.secondary = v.into(),
            "Glow Colour" if v.is_empty() || is_hex(v) => p.glow_colour = v.into(),
            "Glow" => if let Some(n) = v.parse().ok().filter(|n| *n <= 100) { p.glow = n },
            "Background" if catalog::is_background(v) => p.background = v.into(),
            "Italic Font" => p.italic = v == "On",
            "Glow X" => if let Some(n) = share(v) { p.glow_x = n },
            "Glow Y" => if let Some(n) = share(v) { p.glow_y = n },
            _ => {}
        }
    }
}

/// `chosen` is what the person picked; `seen` what was on screen a moment ago.
#[derive(Debug)]
pub struct Look { chosen: Lines, seen: Lines }

impl Look {
    /// From the contents of `look.txt`; without one, the Default Card.
    pub fn new(text: &str) -> Self {
        let (mut p, mut v) = (Profile::default(), View::default());
        apply(text, &mut p, &mut v);
        let l = lines(&p, v);
        Self { chosen: l.clone(), seen: l }
    }

    pub fn to_text(&self) -> String { KEYS.iter().zip(&self.chosen).fold(HEAD.to_string(), |s, (k, v)| s + k + "=" + v + "\n") }

    /// A new card with the chosen look.
    pub fn card(&mut self) -> (Profile, View) {
        let (mut p, mut v) = (Profile::default(), View::default());
        apply(&self.to_text(), &mut p, &mut v);
        self.skip(&p, v);
        (p, v)
    }

    /// The look on screen came from a profile, so it is not a choice to remember.
    pub fn skip(&mut self, p: &Profile, v: View) { self.seen = lines(p, v); }

    /// Remembers what the person changed, and only that. True when there was anything.
    pub fn note(&mut self, p: &Profile, v: View) -> bool {
        let now = lines(p, v);
        let mut changed = false;
        for ((now, seen), chosen) in now.iter().zip(&self.seen).zip(&mut self.chosen) {
            if now != seen { changed |= now != chosen; chosen.clone_from(now); }
        }
        self.seen = now;
        changed
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_first_launch_is_the_default_card() {
        let mut l = Look::new("");
        assert_eq!(l.to_text(), format!("{HEAD}Card=Info\nStyle=2D\nPrimary Colour=#FF7B00\nSecondary Colour=#31393A\nGlow Colour=\nGlow=50\nBackground=Stripes\nItalic Font=Off\nGlow X=0.2\nGlow Y=0.36\n"));
        let (p, v) = l.card();
        assert_eq!((p.level, p.morale, v), ([None; 9], 50, View::default()));
    }

    #[test]
    fn a_chosen_look_comes_back_without_driver_details() {
        let mut l = Look::new("");
        let p = Profile { name: "Someone".into(), primary: "#123456".into(), glow_colour: "#ABCDEF".into(), glow: 0, glow_x: 0.75, glow_y: 1.0, background: String::new(), italic: true, ..Default::default() };
        let v = View { trading: true, three_d: true };
        assert!(l.note(&p, v));
        let (q, w) = Look::new(&l.to_text()).card();
        assert_eq!((q.primary, q.glow_colour, q.glow, [q.glow_x, q.glow_y], q.background, q.italic, w), ("#123456".into(), "#ABCDEF".into(), 0, [0.75, 1.0], String::new(), true, v));
        assert!(q.name.is_empty());
    }

    #[test]
    fn opening_a_profile_does_not_change_the_choice() {
        let mut l = Look::new("");
        let (mut p, v) = l.card();
        p.primary = "#0F0".into();
        assert!(l.note(&p, v) && !l.note(&p, v));
        // someone else's card, on which only the glow is changed
        let mut other = Profile::from_text("Primary Colour=#0000FF\nBackground=Grid\n").0;
        l.skip(&other, v);
        assert!(!l.note(&other, v));
        other.glow = 80;
        assert!(l.note(&other, v));
        // New: own colour and background, the new glow, no italics
        let (n, _) = l.card();
        assert_eq!((n.primary.as_str(), n.background.as_str(), n.glow, n.italic), ("#0F0", "Stripes", 80, false));
    }

    #[test]
    fn damaged_lines_keep_the_defaults() {
        let l = Look::new("Primary Colour=red\nSecondary Colour=\nGlow Colour=#1\nGlow=900\nGlow X=1.5\nGlow Y=NaN\nBackground=Clouds\nhello");
        assert_eq!(l.to_text(), Look::new("").to_text());
    }
}
