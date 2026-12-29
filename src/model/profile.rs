//! A driver's profile and its text format: `Key=Value` lines that people may open and change in Notepad.
//!
//! The format is the one StatRacers has used since the beginning. Files made here open in version 1 and the other
//! way round, so keys are never renamed and lines that are missing keep their old meaning (`Profile::unwritten`).
use super::catalog::{self, CAREER_CELLS, MAX_LEVEL, MAX_TRAITS, STATS};
use serde::{Deserialize, Serialize};

/// How far a picture may be moved by a file. The interface offers less.
const MOST: f32 = 9999.0;

const HEAD: &str = "# Edit the text after each = sign, save, then use Open profile.\n";

/// Names of traits that were reworded. Old files keep working.
const RENAMED: [(&str, &str); 23] = [
    ("Wilts At Home", "Wilts at Home"),
    ("Bad at Feedback", "Poor at Feedback"),
    ("Broadened horizons", "Broadened Horizons"),
    ("Committed to Religion", "Committed to Faith"),
    ("Crash Big in %Location Name%", "Big Crash at %Location Name%"),
    ("Handles Complex Steering Wheel", "Handles Complex Steering Wheels"),
    ("Ice man", "Ice Man"),
    ("Nice guy/girl", "Nice Guy or Girl"),
    ("Old", "Veteran Age"),
    ("Overtake Speciality", "Overtaking Specialist"),
    ("Auditioning For Films", "Auditioning for Films"),
    ("Broke Up With Teammate", "Broke Up with Teammate"),
    ("Cycling Racer", "Racing Bicycles"),
    ("Drift Racer", "Racing Drift Cars"),
    ("Fight With Mechanic", "Fight with a Mechanic"),
    ("Fitness Courses", "Taking Fitness Courses"),
    ("Gym Rat", "Gym Enthusiast"),
    ("Joined Modelling Agency", "Joined a Modeling Agency"),
    ("Likes Changeable Conditions (temporary)", "Thrives on Intermediates"),
    ("Mid Life Crisis", "Midlife Crisis"),
    ("Rival With Driver", "Rival with a Driver"),
    ("Top of The World", "Top of the World"),
    ("Training for Pilot's License", "Training for a Pilot's License"),
];

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Profile {
    pub name: String,
    pub number: String,
    pub nationality: String,
    pub age: String,
    pub team: String,
    pub primary: String,
    pub secondary: String,
    /// Full path of the picture, or empty.
    pub portrait: String,
    pub logo: String,
    pub biography: String,
    pub quote: String,
    /// Statistics from 0 to 20, in the order of `STATS`.
    pub level: [u8; 9],
    /// Kept only because version 1 wrote it. It is not shown anywhere.
    pub progress: [u8; 9],
    pub morale: u8,
    /// Trait names. A trait that belongs to a track is stored as "name @ track".
    pub traits: Vec<String>,
    /// Season, team, championship, position and points. The cards show the first three rows; more rows in a file are kept.
    pub career: Vec<Vec<String>>,
    pub zoom: f32,
    pub pan: [f32; 2],
    pub logo_zoom: f32,
    pub logo_pan: [f32; 2],
    /// Name of a background, or empty for Plain.
    pub background: String,
    pub glow: u8,
    /// Hex colour of the glow. Empty means it follows the primary colour.
    pub glow_colour: String,
    pub italic: bool,
}

/// The Default Card: what the very first launch shows.
impl Default for Profile {
    fn default() -> Self {
        Self {
            name: String::new(), number: String::new(), nationality: String::new(), age: String::new(), team: String::new(),
            primary: "#FF7B00".into(), secondary: "#31393A".into(), portrait: String::new(), logo: String::new(), biography: String::new(), quote: String::new(),
            level: [0, 1, 3, 5, 7, 10, 13, 17, 20], progress: some_progress(), morale: 50, traits: vec![], career: vec![],
            zoom: 1.0, pan: [0.0; 2], logo_zoom: 1.0, logo_pan: [0.0; 2], background: "Stripes".into(), glow: 50, glow_colour: String::new(), italic: false,
        }
    }
}

/// Version 1 expects these lines, with any value.
fn some_progress() -> [u8; 9] {
    let mut x = std::time::UNIX_EPOCH.elapsed().map_or(1, |d| d.as_nanos() as u64) | 1;
    std::array::from_fn(|_| { x ^= x << 13; x ^= x >> 7; x ^= x << 17; (x % 101) as u8 })
}

fn number(v: &str, max: u8) -> Option<u8> { v.parse().ok().filter(|n| *n <= max) }

/// A size or position from a file. Words, NaN and infinity give the usual value.
fn measure(v: &str, usual: f32, min: f32, max: f32) -> f32 { v.replace(',', ".").parse::<f32>().ok().filter(|n| n.is_finite()).unwrap_or(usual).clamp(min, max) }

/// The current name of a trait, or None when StatRacers no longer has it.
fn current_trait(v: &str) -> Result<String, String> {
    let (name, track) = v.split_once(" @ ").map_or((v, None), |(n, t)| (n, Some(t)));
    let name = RENAMED.iter().find(|r| r.0 == name).map_or(name, |r| r.1);
    let full = track.map_or_else(|| name.to_string(), |t| format!("{name} @ {t}"));
    if catalog::is_trait(name) { Ok(full) } else { Err(full) }
}

impl Profile {
    /// Values for lines that a file leaves out. Files from older versions count on these, so they must not follow the
    /// Default Card: a change here changes how people's old cards look.
    fn unwritten() -> Self {
        Self { level: [10; 9], morale: 75, italic: true, primary: "#E6005C".into(), secondary: "#17171C".into(), ..Default::default() }
    }

    /// The lines that are plain text, in the order they are written.
    fn texts(&mut self) -> [(&'static str, &mut String); 11] {
        [("Driver Name", &mut self.name), ("Racing Number", &mut self.number), ("Nationality", &mut self.nationality), ("Age", &mut self.age), ("Team", &mut self.team),
            ("Primary Colour", &mut self.primary), ("Secondary Colour", &mut self.secondary), ("Portrait", &mut self.portrait), ("Team Logo", &mut self.logo),
            ("Biography", &mut self.biography), ("Quote", &mut self.quote)]
    }

    pub fn to_text(&self) -> String {
        let mut s = String::from(HEAD);
        for (k, v) in self.clone().texts() { s += &format!("{k}={}\n", v.replace("\r\n", "\n").replace(['\n', '\r'], "\\n")); }
        s += &format!("Morale={}\nZoom={}\nMove X={}\nMove Y={}\n\n# Level 0-20\n", self.morale, self.zoom, self.pan[0], self.pan[1]);
        for (i, name) in STATS.iter().enumerate() { s += &format!("{name}={}\n{name} Progress={}\n", self.level[i], self.progress[i]); }
        s += &format!("Logo Zoom={}\nLogo X={}\nLogo Y={}\nBackground={}\nGlow={}\nGlow Colour={}\nItalic Font={}\n",
            self.logo_zoom, self.logo_pan[0], self.logo_pan[1], self.background, self.glow, self.glow_colour, if self.italic { "On" } else { "Off" });
        s += "\n# Up to 5 Trait= lines\n";
        for t in &self.traits { s += &format!("Trait={t}\n"); }
        s += "\n# Career=Season | Team | Championship | Position | Points\n";
        let used = self.career.iter().rposition(|r| r.iter().any(|c| !c.trim().is_empty())).map_or(0, |i| i + 1);
        for row in &self.career[..used] { s += &format!("Career={}\n", row.iter().map(|c| c.trim().replace(['\n', '\r', '|'], " ")).collect::<Vec<_>>().join("|")); }
        s
    }

    /// Reads a profile. The second part lists, in plain words, every line that could not be used.
    pub fn from_text(text: &str) -> (Self, Vec<String>) {
        let mut p = Self::unwritten();
        let mut bad = vec![];
        for line in text.trim_start_matches('\u{feff}').lines().map(str::trim) {
            if line.is_empty() || line.starts_with(['#', '[']) { continue; }
            let Some((k, v)) = line.split_once('=') else { bad.push(format!("No = in: {line}")); continue };
            let (k, v) = (k.trim(), v.trim());
            if let Err(why) = p.set(k, v) { bad.push(why.unwrap_or_else(|| format!("Ignored: {line}"))); }
        }
        (p, bad)
    }

    /// Whether a text has anything to do with StatRacers. Without this, opening a shopping list would empty the card.
    pub fn is_profile(text: &str) -> bool {
        let mut p = Self::unwritten();
        text.trim_start_matches('\u{feff}').lines().filter_map(|l| l.split_once('=')).any(|(k, v)| p.set(k.trim(), v.trim()).is_ok())
    }

    /// Takes over one line. Err carries its own explanation, or None for the general one.
    fn set(&mut self, k: &str, v: &str) -> Result<(), Option<String>> {
        if let Some((_, text)) = self.texts().into_iter().find(|t| t.0 == k) {
            *text = match k {
                "Biography" => v.replace("\\n", "\n"),
                // a folder may be called "new": here \n is part of the path, not a line break
                "Portrait" | "Team Logo" => v.into(),
                _ => v.replace("\\n", " "),
            };
            return Ok(());
        }
        let level = |name: &str| STATS.iter().position(|s| *s == name);
        if let Some(i) = level(k) { self.level[i] = number(v, MAX_LEVEL).ok_or(None)?; return Ok(()); }
        if let Some(i) = k.strip_suffix(" Progress").and_then(level) { self.progress[i] = number(v, 100).ok_or(None)?; return Ok(()); }
        match k {
            "Morale" => self.morale = number(v, 100).ok_or(None)?,
            "Glow" => self.glow = number(v, 100).ok_or(None)?,
            "Glow Colour" => self.glow_colour = v.into(),
            "Italic Font" => self.italic = !v.eq_ignore_ascii_case("off"),
            "Background" => self.background = v.into(),
            "Zoom" => self.zoom = measure(v, 1.0, 1.0, 4.0),
            "Move X" => self.pan[0] = measure(v, 0.0, -MOST, MOST),
            "Move Y" => self.pan[1] = measure(v, 0.0, -MOST, MOST),
            "Logo Zoom" => self.logo_zoom = measure(v, 1.0, 0.3, 3.0),
            "Logo X" => self.logo_pan[0] = measure(v, 0.0, -MOST, MOST),
            "Logo Y" => self.logo_pan[1] = measure(v, 0.0, -MOST, MOST),
            "Career" => self.career.push(v.split('|').map(|c| c.trim().to_string()).collect()),
            "Trait" => match current_trait(v) {
                Err(gone) => return Err(Some(format!("Trait no longer available: {gone}"))),
                Ok(t) if self.traits.len() < MAX_TRAITS => self.traits.push(t),
                Ok(_) => return Err(None),
            },
            // lines of early versions that no longer mean anything
            "Marketability" | "Font" | "Frame" => {}
            _ => return Err(None),
        }
        Ok(())
    }

    /// Makes data from the interface safe to keep: right number of cells, values within range.
    pub fn tidy(mut self) -> Self {
        for l in &mut self.level { *l = (*l).min(MAX_LEVEL); }
        self.morale = self.morale.min(100);
        self.glow = self.glow.min(100);
        self.traits.retain(|t| current_trait(t).is_ok());
        self.traits.truncate(MAX_TRAITS);
        for r in &mut self.career { while r.len() < CAREER_CELLS { r.push(String::new()); } }
        self
    }

    /// The same card with another look, for telling whether anything but the look was changed.
    pub fn with_look_of(&self, other: &Self) -> Self {
        Self { primary: other.primary.clone(), secondary: other.secondary.clone(), glow_colour: other.glow_colour.clone(), glow: other.glow,
            background: other.background.clone(), italic: other.italic, progress: other.progress, ..self.clone() }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn read(s: &str) -> Profile { let (p, bad) = Profile::from_text(s); assert!(bad.is_empty(), "{bad:?}"); p }

    #[test]
    fn everything_survives_saving() {
        let p = Profile {
            name: "Zoë Müller".into(), number: "007".into(), nationality: "Japan".into(), age: "26".into(), team: "A = B".into(), portrait: "C:\\Bilder\\größe.png".into(),
            biography: "First line.\n\nSecond paragraph.".into(), quote: "“Quoted”".into(), level: [1, 2, 3, 4, 5, 6, 7, 8, 20], morale: 0, glow: 0, glow_colour: "#FFAA00".into(),
            traits: vec!["Born Leader".into(), "Home Race Hero @ Suzuka".into()], career: vec![vec!["2024".into(), "Team".into(), "".into(), "1st".into(), "9999".into()]],
            zoom: 1.25, pan: [-12.5, 40.0], logo_zoom: 0.5, logo_pan: [1.0, -2.0], background: String::new(), italic: true, ..Default::default()
        };
        assert_eq!(read(&p.to_text()), p);
    }

    #[test]
    fn missing_lines_keep_the_values_older_files_count_on() {
        let p = read("Primary Colour=#123456\nGlow=20\n");
        assert_eq!((p.primary.as_str(), p.secondary.as_str(), p.level, p.morale, p.glow, p.italic, p.background.as_str()), ("#123456", "#17171C", [10; 9], 75, 20, true, "Stripes"));
        assert_eq!(Profile::default().level, [0, 1, 3, 5, 7, 10, 13, 17, 20]);
    }

    #[test]
    fn unusable_lines_are_named_and_change_nothing() {
        let (p, bad) = Profile::from_text("\u{feff}# note\n[part]\nhello\nLogo X=1,5\nMorale=101\nBraking=21\nFocus=-1\nGlow=abc\nTrait=Gone For Good\nColour=red\nZoom=NaN\nMove X=inf\nLogo Zoom=99\n");
        assert_eq!(bad, ["No = in: hello", "Ignored: Morale=101", "Ignored: Braking=21", "Ignored: Focus=-1", "Ignored: Glow=abc", "Trait no longer available: Gone For Good", "Ignored: Colour=red"]);
        assert_eq!((p.morale, p.level, p.glow, p.zoom, p.pan, p.logo_zoom, p.logo_pan), (75, [10; 9], 50, 1.0, [0.0; 2], 3.0, [1.5, 0.0]));
    }

    #[test]
    fn folders_that_start_with_n_are_not_line_breaks() {
        let p = read("Portrait=C:\\Users\\nadia\\new.png\nTeam Logo=D:\\nascar.png\nBiography=one\\ntwo\n");
        assert_eq!((p.portrait.as_str(), p.logo.as_str(), p.biography.as_str()), ("C:\\Users\\nadia\\new.png", "D:\\nascar.png", "one\ntwo"));
        assert_eq!(read(&p.to_text()), Profile { progress: p.progress, ..p });
    }

    #[test]
    fn other_text_files_are_recognised() {
        assert!(!Profile::is_profile("milk\neggs = 12\n# note"));
        assert!(!Profile::is_profile(""));
        assert!(Profile::is_profile("\u{feff}# hi\nAge=26"));
    }

    #[test]
    fn renamed_traits_are_translated() {
        for (old, new) in RENAMED {
            assert!(catalog::is_trait(new), "{new}");
            assert_eq!(read(&format!("Trait={old}")).traits, [new]);
        }
        assert_eq!(read("Trait=Wilts At Home @ Fuji Speedway").traits, ["Wilts at Home @ Fuji Speedway"]);
    }

    #[test]
    fn a_sixth_trait_is_reported() {
        let (p, bad) = Profile::from_text("Trait=Racer\nTrait=Dumb\nTrait=Podium\nTrait=Chaser\nTrait=Chatty\nTrait=Happy\n");
        assert_eq!((p.traits.len(), bad), (5, vec!["Ignored: Trait=Happy".to_string()]));
    }

    #[test]
    fn extra_career_rows_are_kept_and_empty_ones_at_the_end_dropped() {
        let p = read("Career=2020|A\nCareer=2021 | B | C | 1st | 20\nCareer=||||\nCareer=2023|D|E|2|3\nCareer=||||\n");
        assert_eq!(p.career.len(), 5);
        let again = read(&p.to_text());
        assert_eq!((again.career.len(), again.career[3][1].as_str(), again.career[2].concat().as_str()), (4, "D", ""));
    }

    #[test]
    fn the_sample_of_version_one_opens() {
        let p = read(include_str!("../../tests/profiles/v0_sample.txt"));
        assert_eq!((p.name.as_str(), p.traits.len(), p.career[2][3].as_str(), p.level[8]), ("Lily Yoshimi", 2, "-", 18));
    }
}
