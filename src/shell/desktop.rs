//! File windows and messages. They run beside the window's own thread, so the interface never freezes behind them.
use super::Event;
use rfd::{FileDialog, MessageButtons, MessageDialog, MessageDialogResult, MessageLevel};
use statracers::api::{Desktop, Pick, Target, WindowAction, PICTURE_TYPES};
use std::{num::NonZeroIsize, path::{Path, PathBuf}};
use tao::{event_loop::EventLoopProxy, rwh_06::{DisplayHandle, HandleError, HasDisplayHandle, HasWindowHandle, RawWindowHandle, Win32WindowHandle, WindowHandle}};

/// The window's number. The window itself must stay on its own thread; its number may travel.
#[derive(Clone, Copy)]
pub struct Owner(pub isize);

impl HasWindowHandle for Owner {
    fn window_handle(&self) -> Result<WindowHandle<'_>, HandleError> {
        let hwnd = NonZeroIsize::new(self.0).ok_or(HandleError::Unavailable)?;
        // SAFETY: the window lives as long as the program, and Windows checks the number itself
        Ok(unsafe { WindowHandle::borrow_raw(RawWindowHandle::Win32(Win32WindowHandle::new(hwnd))) })
    }
}
impl HasDisplayHandle for Owner { fn display_handle(&self) -> Result<DisplayHandle<'_>, HandleError> { Ok(DisplayHandle::windows()) } }

pub struct Native { pub window: Owner, pub events: EventLoopProxy<Event> }

impl Desktop for Native {
    fn choose_profile(&self, near: Option<&Path>) -> Option<PathBuf> {
        let mut ask = FileDialog::new().set_parent(&self.window).set_title("Open profile").add_filter("Driver profile", &["txt"]);
        if let Some(d) = near.and_then(Path::parent) { ask = ask.set_directory(d); }
        ask.pick_file()
    }

    fn choose_picture(&self) -> Option<PathBuf> {
        FileDialog::new().set_parent(&self.window).set_title("Choose a picture").add_filter("Pictures", &PICTURE_TYPES).pick_file()
    }

    fn choose_files(&self, what: Pick) -> Vec<PathBuf> {
        let (title, name, ends): (_, _, &[&str]) = match what { Pick::Pictures => ("Choose screenshots", "Pictures", &PICTURE_TYPES), Pick::Data => ("Choose a data file", "CSV, JSON or XML", &["csv", "json", "xml", "txt", "tsv"]) };
        let ask = FileDialog::new().set_parent(&self.window).set_title(title).add_filter(name, ends);
        match what { Pick::Pictures => ask.pick_files().unwrap_or_default(), Pick::Data => ask.pick_file().into_iter().collect() }
    }

    fn choose_folder(&self) -> Option<PathBuf> { FileDialog::new().set_parent(&self.window).set_title("Choose the folder with the game's files").pick_folder() }

    fn choose_target(&self, kind: Target, suggest: &Path) -> Option<PathBuf> {
        let (title, name, end) = match kind { Target::Profile => ("Save profile", "Driver profile", "txt"), Target::Picture => ("Export PNG", "PNG picture", "png"), Target::Print => ("Export both sides", "PDF for printing", "pdf") };
        let mut ask = FileDialog::new().set_parent(&self.window).set_title(title).add_filter(name, &[end]);
        if let Some(d) = suggest.parent().filter(|d| !d.as_os_str().is_empty()) { ask = ask.set_directory(d); }
        if let Some(n) = suggest.file_name() { ask = ask.set_file_name(n.to_string_lossy()); }
        ask.save_file()
    }

    fn confirm(&self, question: &str) -> bool {
        MessageDialog::new().set_parent(&self.window).set_level(MessageLevel::Warning).set_title("StatRacers").set_description(question).set_buttons(MessageButtons::YesNo).show() == MessageDialogResult::Yes
    }

    fn window(&self, what: WindowAction) { let _ = self.events.send_event(Event::Window(what)); }

    fn reveal(&self, file: &Path) {
        use std::os::windows::process::CommandExt;
        // Explorer wants the comma and quotes exactly like this
        let _ = std::process::Command::new("explorer.exe").raw_arg(format!("/select,\"{}\"", file.display())).spawn();
    }

    fn program(&self) -> Option<PathBuf> { std::env::current_exe().ok() }

    /// Windows itself starts the browser. The Explorer would take the = and & of a longer address for signs of its own.
    fn browse(&self, page: &str) {
        use windows_sys::Win32::{System::Com::{CoInitializeEx, CoUninitialize, COINIT_APARTMENTTHREADED, COINIT_DISABLE_OLE1DDE}, UI::{Shell::ShellExecuteW, WindowsAndMessaging::SW_SHOWNORMAL}};
        if !page.starts_with("https://") || statracers::online::told_stand_in(page) { return; }
        let wide = |s: &str| s.encode_utf16().chain([0]).collect::<Vec<u16>>();
        let (open, page) = (wide("open"), wide(page));
        // SAFETY: every request has a thread of its own, so this one is free to use; both texts live longer than the call and end with 0
        unsafe {
            let ready = CoInitializeEx(std::ptr::null(), (COINIT_APARTMENTTHREADED | COINIT_DISABLE_OLE1DDE) as u32) >= 0;
            ShellExecuteW(std::ptr::null_mut(), open.as_ptr(), page.as_ptr(), std::ptr::null(), std::ptr::null(), SW_SHOWNORMAL);
            if ready { CoUninitialize(); }
        }
    }
}

/// A plain message for when the interface itself cannot be shown.
pub fn alarm(text: &str) { MessageDialog::new().set_level(MessageLevel::Error).set_title("StatRacers").set_description(text).show(); }

/// Save first (yes), leave at once (no), or neither.
pub fn ask_to_save(question: &str) -> Option<bool> {
    match MessageDialog::new().set_level(MessageLevel::Warning).set_title("StatRacers").set_description(question).set_buttons(MessageButtons::YesNoCancel).show() {
        MessageDialogResult::Yes => Some(true),
        MessageDialogResult::No => Some(false),
        _ => None,
    }
}

pub fn ask_plainly(question: &str) -> bool {
    MessageDialog::new().set_level(MessageLevel::Warning).set_title("StatRacers").set_description(question).set_buttons(MessageButtons::YesNo).show() == MessageDialogResult::Yes
}
