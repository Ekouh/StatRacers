//! Profiles of every age, from hand-made ones to files of version 1.0.2. People's old files must never stop working.
use statracers::model::profile::Profile;
use std::{fs, path::Path};

fn read(name: &str) -> (Profile, Vec<String>) {
    let text = fs::read_to_string(Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/profiles").join(name)).unwrap();
    assert!(Profile::is_profile(&text), "{name}");
    Profile::from_text(&text)
}

#[test]
fn a_file_of_version_1_0_2_is_saved_again_without_any_change() {
    let (p, notes) = read("01-complete-v102.txt");
    assert!(notes.is_empty(), "{notes:?}");
    assert_eq!((p.level, p.morale, p.zoom, p.pan, p.logo_zoom, p.logo_pan), ([16, 17, 15, 17, 15, 16, 16, 17, 18], 87, 1.25, [-42.5, 17.0], 0.8, [-12.0, 6.5]));
    assert_eq!((p.background.as_str(), p.glow, p.glow_colour.as_str(), p.italic), ("Hexagon", 35, "#00927E", false));
    assert_eq!(p.to_text(), include_str!("profiles/01-complete-v102.txt").replace("\r\n", "\n"));
}

#[test]
fn lines_an_old_file_leaves_out_keep_their_old_meaning() {
    let (p, notes) = read("02-old-few-lines.txt");
    assert!(notes.is_empty());
    assert_eq!((p.primary.as_str(), p.secondary.as_str(), p.glow_colour.as_str(), p.level, p.morale, p.italic), ("#0055AA", "#17171C", "", [10; 9], 75, true));
}

#[test]
fn every_renamed_trait_is_found_again() {
    for (file, traits) in [
        ("03-renamed-traits-a.txt", ["Wilts at Home @ Silverstone", "Poor at Feedback", "Broadened Horizons", "Committed to Faith", "Big Crash at %Location Name% @ Monza"]),
        ("04-renamed-traits-b.txt", ["Handles Complex Steering Wheels", "Ice Man", "Nice Guy or Girl", "Veteran Age", "Overtaking Specialist"]),
        ("05-renamed-traits-c.txt", ["Auditioning for Films", "Broke Up with Teammate", "Racing Bicycles", "Racing Drift Cars", "Fight with a Mechanic"]),
        ("06-renamed-traits-d.txt", ["Taking Fitness Courses", "Gym Enthusiast", "Joined a Modeling Agency", "Thrives on Intermediates", "Midlife Crisis"]),
        ("07-renamed-traits-e.txt", ["Rival with a Driver", "Top of the World", "Training for a Pilot's License", "Wilts at Home", "Big Crash at %Location Name%"]),
    ] {
        let (p, notes) = read(file);
        assert!(notes.is_empty(), "{file}: {notes:?}");
        assert_eq!(p.traits, traits, "{file}");
    }
}

#[test]
fn traits_keep_any_track_that_was_typed() {
    let (p, notes) = read("08-track-traits.txt");
    assert!(notes.is_empty());
    assert_eq!(p.traits, ["Home Race Hero @ Suzuka", "Wilts at Home @ Nürburgring", "%Location Name% Expert @ Spa-Francorchamps", "Big Crash at %Location Name% @ Portimão", "Home Race Hero @ My Own Circuit"]);
}

#[test]
fn early_files_open_and_say_what_is_gone() {
    let (p, notes) = read("09-legacy-lines-bom-crlf.txt");
    assert_eq!(notes, ["Ignored: Career History=", "Trait no longer available: Pay Driver", "Trait no longer available: Hates Team Orders", "Ignored: Trait=Racer"]);
    assert_eq!(p.traits, ["Aggressive", "Ambitious", "Rock Solid", "Smart", "Stable"]);
    assert_eq!((p.name.as_str(), p.morale, p.level[0], p.level[1], p.progress[0]), ("Legacy Driver", 60, 12, 13, 50));
    assert_eq!(p.career, [["2020", "Old Team", "Formula Ford", "1st", "200"]]);
}

#[test]
fn unusable_numbers_are_named_and_never_reach_the_card() {
    let (p, notes) = read("10-bad-numbers.txt");
    assert_eq!(notes, ["Ignored: Morale=101", "Ignored: Braking=21", "Ignored: Cornering=-1", "Ignored: Smoothness=15.5", "Ignored: Overtaking=", "Ignored: Fitness=1 2", "Ignored: Feedback=300",
        "Ignored: Focus Progress=101", "Ignored: Glow=300", "No = in: Hello world", "Ignored: Unknown Key=5", "Ignored: driver name=wrong capitals"]);
    assert_eq!((p.level, p.morale, p.glow, p.italic), ([10, 10, 10, 10, 7, 7, 10, 10, 20], 75, 50, true));
    for v in [p.zoom, p.pan[0], p.pan[1], p.logo_zoom, p.logo_pan[0], p.logo_pan[1]] { assert!(v.is_finite() && v.abs() <= 9999.0, "{v}"); }
}

#[test]
fn nothing_too_long_is_ever_shortened_by_opening() {
    let (p, notes) = read("11-over-long-texts.txt");
    assert!(notes.is_empty());
    let long = |s: &str| s.chars().count();
    assert_eq!((long(&p.name), long(&p.number), long(&p.age), long(&p.team), long(&p.biography), long(&p.quote)), (44, 7, 4, 53, 657, 327));
}

#[test]
fn picture_folders_are_not_mistaken_for_line_breaks() {
    let (p, notes) = read("12-line-breaks-and-missing-pictures.txt");
    assert!(notes.is_empty());
    assert_eq!((p.name.as_str(), p.portrait.as_str(), p.biography.matches('\n').count()), ("Breaks & Signs = # |", r"C:\StatRacers-Test\new\nascar.png", 3));
    assert_eq!(Profile::from_text(&p.to_text()).0.portrait, p.portrait);
}

#[test]
fn all_career_rows_are_kept() { assert_eq!(read("14-career-rows.txt").0.career.len(), 5); }

#[test]
fn every_file_survives_saving_twice() {
    let mut seen = 0;
    for f in fs::read_dir(Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/profiles")).unwrap() {
        let name = f.unwrap().file_name().into_string().unwrap();
        let once = read(&name).0.to_text();
        let (again, notes) = Profile::from_text(&once);
        assert!(notes.is_empty(), "{name}: {notes:?}");
        assert_eq!(again.to_text(), once, "{name}");
        seen += 1;
    }
    assert_eq!(seen, 16);
}
