//! StatRacers-Updater.exe: put it beside StatRacers and start it. It carries the new program inside itself.
#![windows_subsystem = "windows"]
#[path = "../../src/exe.rs"]
mod exe;
mod update;

use rfd::{FileDialog, MessageButtons, MessageDialog, MessageDialogResult, MessageLevel};
use std::{env, path::PathBuf, process::Command};
use update::Refusal;

static NEW: &[u8] = include_bytes!(env!("NEW_PROGRAM"));
const WEBVIEW_PAGE: &str = "https://go.microsoft.com/fwlink/p/?LinkId=2124703";

fn window(text: &str) -> MessageDialog { MessageDialog::new().set_title("StatRacers Updater").set_description(text) }
fn say(text: &str) { window(text).show(); }

/// Whether Windows has the part that StatRacers 2 draws its window with. Windows 11 always does.
fn webview_there() -> bool {
    use windows_sys::Win32::System::Registry::{RegGetValueW, HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE, RRF_RT_REG_SZ};
    let wide = |s: &str| s.encode_utf16().chain([0]).collect::<Vec<u16>>();
    const CLIENT: &str = r"Microsoft\EdgeUpdate\Clients\{F3017226-FE2A-4295-8BDF-00C3A9A7E4C5}";
    [(HKEY_LOCAL_MACHINE, r"SOFTWARE\WOW6432Node\"), (HKEY_LOCAL_MACHINE, r"SOFTWARE\"), (HKEY_CURRENT_USER, r"Software\")].into_iter().any(|(root, base)| {
        let (key, name, mut text, mut size) = (wide(&format!("{base}{CLIENT}")), wide("pv"), [0_u16; 64], 128_u32);
        // SAFETY: every pointer is to a live buffer, and `size` is the size of `text` in bytes
        let found = unsafe { RegGetValueW(root, key.as_ptr(), name.as_ptr(), RRF_RT_REG_SZ, std::ptr::null_mut(), text.as_mut_ptr().cast(), &mut size) } == 0;
        let version = String::from_utf16_lossy(&text);
        let version = version.trim_end_matches('\0');
        found && !version.is_empty() && version != "0.0.0.0"
    })
}

fn main() {
    let me = env::current_exe().unwrap_or_default();
    let folder = me.parent().map(PathBuf::from).unwrap_or_default();
    if !webview_there() {
        let answer = window("The new StatRacers needs Microsoft Edge WebView2, a free part of Windows that is missing on this PC. Nothing was changed.\n\nOpen Microsoft's download page? Install it, then start this updater again.")
            .set_level(MessageLevel::Warning).set_buttons(MessageButtons::YesNo).show();
        if answer == MessageDialogResult::Yes { let _ = Command::new("explorer.exe").arg(WEBVIEW_PAGE).spawn(); }
        return;
    }
    let old = update::find(&folder).or_else(|| {
        say("Please choose the StatRacers program you want to update.\n\nBefore version 1.0.2 it was called driver-card.exe.");
        FileDialog::new().set_title("Choose the StatRacers program").add_filter("Program", &["exe"]).pick_file()
    });
    let Some(old) = old else { return };
    let done = loop {
        match update::replace(&old, NEW) {
            Ok(done) => break done,
            Err(Refusal::Open) => {
                let answer = window("StatRacers is still open. Save your driver, close StatRacers, then press OK.").set_level(MessageLevel::Warning).set_buttons(MessageButtons::OkCancel).show();
                if answer != MessageDialogResult::Ok { return say("Nothing was changed."); }
            }
            Err(Refusal::NotStatRacers) => return say("This file is not StatRacers. Nothing was changed."),
            Err(Refusal::Newer(v)) => return say(&format!("Your StatRacers is version {v}. This updater only has {}, which is older. Nothing was changed.", env!("CARGO_PKG_VERSION"))),
            Err(Refusal::TheUpdater) => return say("This is the updater. Start it again and choose the StatRacers program. Nothing was changed."),
            Err(Refusal::Failed(e)) => return say(&format!("The update did not work. Nothing was changed, and your StatRacers still works.\n\n{e}")),
        }
    };
    let note = if done.renamed { "\n\nThe program has a new name. If you open it from a shortcut or a pinned icon, make a new one from this file." } else { "" };
    say(&format!("Updated to StatRacers {}.\n\nThis is the program:\n{}{note}\n\nIt opens now. The version is shown in its bottom left corner.", env!("CARGO_PKG_VERSION"), done.program.display()));
    let _ = Command::new(&done.program).current_dir(done.program.parent().unwrap_or(&folder)).spawn();
}
