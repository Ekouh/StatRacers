//! Whole workflows through the program's own requests, with someone else answering the file windows.
mod common;
use common::start;
use serde_json::json;
use std::fs;

#[test]
fn saving_opening_and_starting_with_a_file() {
    let r = start(None);
    let card = r.edit(&r.ask("start", json!({})), json!({ "name": "Zoë/Max", "morale": 91 }));
    assert_eq!(card["dirty"], true);
    r.person.will(None);
    assert_eq!(r.save(&card, false)["cancelled"], true);
    let file = r.folder.join("名前 1.txt");
    r.person.will(Some(file.clone()));
    let saved = r.save(&card, false);
    assert_eq!((saved["dirty"].as_bool(), saved["file"].as_str()), (Some(false), file.to_str()));
    assert_eq!(r.person.asked(), ["Profile Zoë Max.txt", "Profile Zoë Max.txt"]);
    // the second time nobody is asked
    r.save(&r.edit(&saved, json!({ "team": "Blue" })), false);
    assert!(r.person.asked().is_empty());
    let new = r.ask("new", json!({}));
    assert_eq!((new["profile"]["name"].as_str(), new["file"].is_null(), new["dirty"].as_bool()), (Some(""), true, Some(false)));
    r.person.will(Some(file.clone()));
    assert_eq!(r.ask("open", r.ask("pick-profile", json!({})))["profile"]["team"], "Blue");
    // a file from a double click is only named at the start, so that a slow one cannot keep the window away
    let r = r.again(Some(&file));
    let first = r.ask("start", json!({}));
    assert_eq!((first["profile"]["name"].as_str(), first["waiting"].as_str()), (Some(""), file.to_str()));
    assert_eq!(r.ask("open", json!({ "path": first["waiting"] }))["profile"]["morale"], 91);
    // after F5 the open card comes back, not the file
    let second = r.ask("start", json!({}));
    assert_eq!((second["profile"]["morale"].as_i64(), second["waiting"].is_null()), (Some(91), true));
}

#[test]
fn files_that_cannot_be_used_leave_the_card_alone() {
    let r = start(None);
    let card = r.edit(&r.ask("start", json!({})), json!({ "name": "Kept" }));
    let list = r.folder.join("shopping.txt");
    fs::write(&list, "milk\neggs=6\n").unwrap();
    for f in [list, r.folder.join("missing.txt"), r.folder.clone()] {
        assert!(r.ask("open", json!({ "path": f }))["error"].as_str().unwrap().contains("could not be opened"));
    }
    assert_eq!(r.edit(&card, json!({}))["dirty"], true);
}

#[test]
fn a_failed_save_keeps_the_card_unsaved() {
    let r = start(None);
    let card = r.edit(&r.ask("start", json!({})), json!({ "name": "A" }));
    r.person.will(Some(r.folder.join("missing folder").join("a.txt")));
    assert!(r.save(&card, false)["error"].as_str().unwrap().starts_with("The profile was not saved"));
    assert_eq!(r.edit(&card, json!({}))["dirty"], true);
}

#[test]
fn only_one_file_window_opens_at_a_time() {
    let r = start(None);
    let card = r.ask("start", json!({}));
    r.person.will(Some(r.folder.join("me.png")));
    std::thread::scope(|s| {
        let thinking = r.person.1.lock().unwrap();
        let first = s.spawn(|| r.ask("pick-picture", json!({})));
        while r.person.0.lock().unwrap().asked.is_empty() { std::thread::yield_now(); }
        // a second one is as if the person had closed it again; everything without a file window still works
        assert_eq!(r.ask("pick-profile", json!({}))["cancelled"], true);
        assert_eq!(r.edit(&card, json!({ "name": "A" }))["dirty"], true);
        drop(thinking);
        assert!(first.join().unwrap()["path"].as_str().unwrap().ends_with("me.png"));
    });
}

#[test]
fn the_look_belongs_to_the_person() {
    let r = start(None);
    let first = r.ask("start", json!({}));
    assert_eq!((first["profile"]["primary"].as_str(), first["view"]["trading"].as_bool()), (Some("#FF7B00"), Some(false)));
    // changing only the look of a card that was never saved loses nothing, so nobody has to be asked
    assert_eq!(r.edit(&first, json!({ "primary": "#00AAFF", "background": "Dots" }))["dirty"], false);
    let other = r.folder.join("other.txt");
    fs::write(&other, "Driver Name=B\nPrimary Colour=#111111\nGlow=20\n").unwrap();
    let opened = r.ask("open", json!({ "path": other }));
    r.edit(&opened, json!({ "glow": 90 }));
    let r = r.again(None);
    let card = r.ask("start", json!({}));
    let look = |k: &str| card["profile"][k].clone();
    assert_eq!((look("primary"), look("background"), look("glow"), look("name")), (json!("#00AAFF"), json!("Dots"), json!(90), json!("")));
}

/// A PNG as the interface draws it: plain colours, 8 bits each. What is in it does not matter here.
fn png(w: u32, h: u32) -> Vec<u8> {
    let chunk = |kind: &[u8], body: &[u8]| [&(body.len() as u32).to_be_bytes()[..], kind, body, &[0; 4]].concat();
    [b"\x89PNG\r\n\x1a\n".to_vec(), chunk(b"IHDR", &[&w.to_be_bytes()[..], &h.to_be_bytes(), &[8, 2, 0, 0, 0]].concat()), chunk(b"IDAT", b"picture"), chunk(b"IEND", b"")].concat()
}

#[test]
fn exporting_one_side_and_both() {
    let r = start(None);
    let side = png(1500, 2100);
    r.person.will(None);
    assert_eq!(r.ask("export", json!({ "name": "A - Info Card", "sides": 1 }))["cancelled"], true);
    assert_eq!(r.api.handle("export/0", &side).status, 404);
    r.person.will(Some(r.folder.join("card")));
    assert_eq!(r.ask("export", json!({ "name": "A - Info Card", "sides": 1 }))["files"][0].as_str(), r.folder.join("card.png").to_str());
    assert_eq!(r.api.handle("export/0", &side).status, 200);
    let written = fs::read(r.folder.join("card.png")).unwrap();
    assert!(written.starts_with(b"\x89PNG") && written[37..41] == *b"pHYs", "{written:?}");
    assert_eq!(r.api.handle("export/2", &side).status, 404);
    assert_eq!(r.api.handle("export/0", b"no picture").status, 422);
    // both sides: Windows asked about "card", so the program asks about the real name
    fs::write(r.folder.join("card.pdf"), "old").unwrap();
    r.person.will(Some(r.folder.join("card")));
    r.person.asked();
    assert_eq!(r.ask("export", json!({ "name": "A", "sides": 2 }))["cancelled"], true);
    assert_eq!(r.person.asked(), ["Print A.pdf", "card.pdf is already in this folder. Replace it?"]);
    r.person.0.lock().unwrap().yes = true;
    r.person.will(Some(r.folder.join("card")));
    let plan = r.ask("export", json!({ "name": "A", "sides": 2 }));
    assert_eq!((plan["files"].as_array().unwrap().len(), plan["print"]["paper"].as_str()), (1, Some("card")));
    // nothing is written before both sides are there, in whatever order they come
    assert_eq!(r.api.handle("export/1", &side).status, 200);
    assert_eq!(fs::read(r.folder.join("card.pdf")).unwrap(), b"old");
    assert_eq!(r.api.handle("export/0", &side).status, 200);
    let written = String::from_utf8_lossy(&fs::read(r.folder.join("card.pdf")).unwrap()).into_owned();
    assert!(written.starts_with("%PDF-") && written.matches("/MediaBox [0 0 180.000 252.000]").count() == 2);
    // a side that cannot be used ends the export, and the file that is there stays
    r.person.will(Some(r.folder.join("card.pdf")));
    r.ask("export", json!({ "name": "A", "sides": 2 }));
    assert_eq!(r.api.handle("export/0", &side).status, 200);
    assert_eq!(r.api.handle("export/1", &png(300, 300)).status, 422);
    assert_eq!(String::from_utf8_lossy(&fs::read(r.folder.join("card.pdf")).unwrap()), written);
    assert_eq!(r.api.handle("export/0", &side).status, 404);
}

#[test]
fn print_settings_are_remembered() {
    let r = start(None);
    assert_eq!(r.ask("start", json!({}))["print"], json!({ "paper": "card", "together": false, "bleed": false, "marks": false, "flip": "long" }));
    r.ask("print-settings", json!({ "paper": "a4", "marks": true }));
    let r = r.again(None);
    assert_eq!(r.ask("start", json!({}))["print"]["paper"], "a4");
    r.person.will(Some(r.folder.join("x.pdf")));
    assert_eq!(r.ask("export", json!({ "name": "A", "sides": 2 }))["print"]["marks"], true);
}

#[test]
fn a_profile_cannot_make_the_program_visit_an_unknown_computer() {
    let r = start(None);
    let shared = r.folder.join("from a friend.txt");
    for picture in [r"\\statracers-test.invalid\share\me.png", r"\\.\UNC\statracers-test.invalid\share\me.png", r"\??\UNC\statracers-test.invalid\share\me.png"] {
        let _ = fs::remove_file(r.folder.join("me.png"));
        fs::write(&shared, format!("Driver Name=A\nPortrait={picture}\n")).unwrap();
        // first the question, and nothing is opened before it is answered
        assert_eq!(r.ask("open", json!({ "path": shared }))["unknown"], json!(["statracers-test.invalid"]));
        assert_ne!(r.ask("start", json!({}))["profile"]["name"], "A");
        let opened = r.ask("open", json!({ "path": shared, "visit": [] }));
        assert!(opened["notes"][0].as_str().unwrap().contains("another computer"));
        // the line itself is not lost
        assert_eq!(opened["profile"]["portrait"], picture);
        assert_eq!(r.ask("picture", json!({ "path": picture }))["error"], "it is on another computer");
        // a copy beside the profile is found
        fs::write(r.folder.join("me.png"), "x").unwrap();
        assert_eq!(r.ask("open", json!({ "path": shared, "visit": [] }))["profile"]["portrait"].as_str(), r.folder.join("me.png").to_str());
        r.ask("new", json!({}));
    }
    // a yes for one computer is no yes for another
    fs::write(&shared, "Portrait=\\\\one.invalid\\a\\1.png\nTeam Logo=\\\\two.invalid\\a\\2.png\n").unwrap();
    assert_eq!(r.ask("open", json!({ "path": shared }))["unknown"], json!(["one.invalid", "two.invalid"]));
    r.ask("open", json!({ "path": shared, "visit": ["one.invalid"] }));
    assert_eq!(r.ask("open", json!({ "path": shared }))["unknown"], json!(["two.invalid"]));
    assert_eq!(r.ask("stop-opening", json!({}))["stopped"], false);
}

#[test]
fn changes_made_by_another_program_are_not_overwritten_silently() {
    let r = start(None);
    let file = r.folder.join("shared.txt");
    fs::write(&file, "Driver Name=A\n").unwrap();
    let card = r.edit(&r.ask("open", json!({ "path": file })), json!({ "team": "Mine" }));
    fs::write(&file, "Driver Name=B\n").unwrap();
    assert_eq!(r.save(&card, false)["changed"].as_str(), file.to_str());
    assert_eq!(fs::read_to_string(&file).unwrap(), "Driver Name=B\n");
    let sure = json!({ "profile": card["profile"], "view": card["view"], "replace": true });
    assert_eq!(r.ask("save", sure)["dirty"], false);
    // its own saving is no surprise, and a file that was deleted is simply written again
    assert_eq!(r.save(&r.edit(&card, json!({ "team": "Two" })), false)["dirty"], false);
    fs::remove_file(&file).unwrap();
    assert_eq!(r.save(&r.edit(&card, json!({ "team": "Three" })), false)["dirty"], false);
}

#[test]
fn the_card_can_be_saved_without_the_interface() {
    let r = start(None);
    let card = r.ask("start", json!({}));
    assert!(!r.api.unsaved());
    r.edit(&card, json!({ "name": "Rescued" }));
    assert!(r.api.unsaved());
    r.person.will(None);
    assert_eq!(r.api.rescue(), Ok(false));
    let file = r.folder.join("rescued.txt");
    r.person.will(Some(file.clone()));
    assert_eq!(r.api.rescue(), Ok(true));
    assert!(fs::read_to_string(file).unwrap().contains("Driver Name=Rescued"));
    assert_eq!(r.ask("start", json!({}))["again"], true);
}

#[test]
fn pictures_that_cannot_be_read_say_why() {
    let r = start(None);
    let bad = r.folder.join("notes.docx");
    fs::write(&bad, "x").unwrap();
    assert!(r.ask("picture", json!({ "path": bad }))["error"].as_str().unwrap().contains("PNG, JPG"));
    assert!(r.ask("picture", json!({ "path": r.folder.join("gone.png") }))["error"].as_str().unwrap().contains("not there any more"));
    assert_eq!(r.api.handle("nonsense", b"{}").status, 404);
}
