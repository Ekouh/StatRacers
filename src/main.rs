//! The StatRacers program: a window that shows the interface in `ui/` and answers it through `statracers::api`.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]
#[cfg(windows)]
mod shell;

#[cfg(windows)]
fn main() {
    // only a program built for testing can be led to a stand-in for the online services
    #[cfg(debug_assertions)]
    if let Ok(a) = std::env::var("STATRACERS_STANDIN") { statracers::online::stand_in(&a); }
    #[cfg(debug_assertions)]
    if std::env::var_os("STATRACERS_AS_WINDOWS_10").is_some() { statracers::online::http::as_windows_10(); }
    shell::run(std::env::args_os().nth(1).map(Into::into));
}

#[cfg(not(windows))]
fn main() { eprintln!("StatRacers runs on Windows."); }
