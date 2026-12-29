//! Remembers where the person leaves the window. Written only when it really changed.
use super::native;
use statracers::storage::{self, place::Place};
use std::time::{Duration, Instant};

/// The window has to be still this long before its place is written down.
const REST: Duration = Duration::from_secs(1);

pub struct Keeper { window: isize, on_disk: Option<Place>, last: Option<Place>, changed: Option<Instant> }

impl Keeper {
    /// Puts the window where it belongs while it is still hidden. The second part tells whether to maximize it.
    pub fn start(window: isize) -> (Self, bool) {
        let screens = native::screens();
        let on_disk = storage::read_settings("window.txt", true, Place::from_text);
        native::dress(window);
        let place = screens.first().map(|home| on_disk.map_or_else(|| Place::first(home), |p| p.fit(&screens)));
        if let Some(p) = place { native::move_to(window, p); }
        (Self { window, on_disk, last: place, changed: None }, place.is_some_and(|p| p.maximized))
    }

    /// Call when the window moved or changed size. Returns when to call `write_if_still`.
    pub fn moved(&mut self) -> Option<Instant> {
        let now = native::place(self.window, self.last)?;
        if self.last == Some(now) { return None; }
        self.last = Some(now);
        self.changed = Some(Instant::now());
        Some(Instant::now() + REST)
    }

    pub fn write_if_still(&mut self) -> Option<Instant> {
        let since = self.changed?;
        if since.elapsed() >= REST { self.write(); None } else { Some(since + REST) }
    }

    pub fn write(&mut self) {
        if self.changed.take().is_none() || self.last == self.on_disk { return; }
        if let Some(p) = self.last { if storage::write_settings("window.txt", &p.to_text()) { self.on_disk = Some(p); } }
    }
}
