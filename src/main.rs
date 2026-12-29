//! The StatRacers program: a window that shows the interface in `ui/` and answers it through `statracers::api`.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]
#[cfg(windows)]
mod shell;

#[cfg(windows)]
fn main() { shell::run(std::env::args_os().nth(1).map(Into::into)); }

#[cfg(not(windows))]
fn main() { eprintln!("StatRacers runs on Windows."); }
