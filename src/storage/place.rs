//! Where the window opens, and `window.txt`, which remembers where the person left it.
//! All numbers are real screen pixels of the whole window, title bar included.

#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Place { pub x: i32, pub y: i32, pub w: i32, pub h: i32, pub scale: f32, pub maximized: bool }

/// Part of a monitor that is free for windows (without the taskbar), and its Windows display scale.
#[derive(Clone, Copy, Debug)]
pub struct Screen { pub x: i32, pub y: i32, pub w: i32, pub h: i32, pub scale: f32 }

/// Largest size a first launch chooses, before display scaling. The card and the settings are both comfortable at this size.
const FIRST: (f32, f32) = (1560.0, 1040.0);

impl Place {
    pub fn to_text(self) -> String {
        format!("# Window settings for StatRacers. Delete this file to go back to the default size.\nX={}\nY={}\nWidth={}\nHeight={}\nScale={}\nMaximized={}\n",
            self.x, self.y, self.w, self.h, self.scale, if self.maximized { "Yes" } else { "No" })
    }

    /// None when anything is missing or makes no sense.
    pub fn from_text(s: &str) -> Option<Self> {
        let get = |k: &str| s.lines().find_map(|l| l.split_once('=').filter(|(a, _)| a.trim() == k).map(|(_, b)| b.trim()));
        let num = |k: &str| get(k)?.parse::<i32>().ok().filter(|n| n.unsigned_abs() < 100_000);
        let p = Self { x: num("X")?, y: num("Y")?, w: num("Width")?, h: num("Height")?, scale: get("Scale")?.parse().ok()?, maximized: get("Maximized")? == "Yes" };
        (p.w >= 300 && p.h >= 300 && (0.5..=8.0).contains(&p.scale)).then_some(p)
    }

    fn overlap(&self, s: &Screen) -> i64 {
        let w = (self.x + self.w).min(s.x + s.w) - self.x.max(s.x);
        let h = (self.y + self.h).min(s.y + s.h) - self.y.max(s.y);
        i64::from(w.max(0)) * i64::from(h.max(0))
    }

    /// First launch: a roomy window in the middle. Small screens start maximized instead.
    pub fn first(s: &Screen) -> Self {
        let (sw, sh) = (s.w as f32 / s.scale, s.h as f32 / s.scale);
        let (w, h) = (FIRST.0.min(sw - 16.0), FIRST.1.min(sh - 24.0));
        let px = |v: f32| (v * s.scale) as i32;
        Self { x: s.x + (s.w - px(w)) / 2, y: s.y + (s.h - px(h)) / 2, w: px(w), h: px(h), scale: s.scale, maximized: w < 1300.0 || h < 760.0 }
    }

    /// Adjusts remembered settings to the monitors that are connected now. The main monitor comes first in `screens`.
    pub fn fit(mut self, screens: &[Screen]) -> Self {
        let Some(home) = screens.first() else { return self };
        let best = screens.iter().max_by_key(|s| self.overlap(s)).filter(|s| self.overlap(s) > 0);
        let s = best.unwrap_or(home);
        // same apparent size if the display scale has changed
        let change = s.scale / self.scale;
        self.w = ((self.w as f32 * change) as i32).min(s.w + 16);
        self.h = ((self.h as f32 * change) as i32).min(s.h + 16);
        self.scale = s.scale;
        // the title bar has to be reachable, otherwise the window goes back to the middle of the screen
        let grip = (self.x + self.w).min(s.x + s.w) - self.x.max(s.x);
        let top = self.y >= s.y - 12 && self.y <= s.y + s.h - 60;
        if best.is_none() || grip < 160 || !top {
            self.x = s.x + (s.w - self.w) / 2;
            self.y = s.y + ((s.h - self.h) / 2).max(0);
        }
        self
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    const HD: Screen = Screen { x: 0, y: 0, w: 1920, h: 1040, scale: 1.0 };
    const QHD: Screen = Screen { x: 0, y: 0, w: 2560, h: 1400, scale: 1.0 };
    const LEFT: Screen = Screen { x: -1920, y: 0, w: 1920, h: 1040, scale: 1.0 };
    const P: Place = Place { x: 200, y: 50, w: 1400, h: 900, scale: 1.0, maximized: false };

    #[test]
    fn the_first_window_fits_the_screen() {
        for s in [HD, QHD, Screen { scale: 1.5, w: 3840, h: 2112, ..HD }, Screen { w: 1680, h: 1010, ..HD }] {
            let p = Place::first(&s);
            assert!(!p.maximized && p.x >= s.x && p.y >= s.y && p.x + p.w <= s.x + s.w && p.y + p.h <= s.y + s.h, "{s:?} {p:?}");
        }
        assert!(Place::first(&Screen { w: 1366, h: 728, ..HD }).maximized);
        assert!(Place::first(&Screen { scale: 2.0, w: 1920, h: 1040, ..HD }).maximized);
    }

    #[test]
    fn remembered_places_are_kept_or_made_safe() {
        assert_eq!(P.fit(&[HD]), P);
        assert_eq!(Place::from_text(&P.to_text()), Some(P));
        // on a second monitor: kept while it is connected, brought back when it is not
        let left = Place { x: -1700, ..P };
        assert_eq!(left.fit(&[HD, LEFT]), left);
        let back = left.fit(&[HD]);
        assert!(back.x >= 0 && back.x + back.w <= 1920 && (back.w, back.h) == (1400, 900));
        // the monitor got smaller, the title bar is above or below the screen, or only a sliver shows
        let small = Place { w: 2500, h: 1390, x: 10, y: 0, ..P }.fit(&[HD]);
        assert!(small.w <= 1936 && small.h <= 1056);
        for p in [Place { y: -300, ..P }, Place { y: 1030, ..P }, Place { x: 1900, ..P }, Place { x: 90_000, y: 90_000, ..P }] {
            let q = p.fit(&[HD]);
            assert!(q.x >= 0 && q.y >= 0 && q.x + 160 < 1920 && q.y < 900, "{p:?} {q:?}");
        }
        // snapped windows reach a few pixels past the edge
        let snap = Place { x: -7, y: 0, w: 974, h: 1047, ..P };
        assert_eq!(snap.fit(&[HD]), snap);
        // display scale changed from 100% to 150%
        assert_eq!(P.fit(&[Screen { scale: 1.5, w: 3840, h: 2100, ..HD }]).w, 2100);
    }

    #[test]
    fn damaged_files_are_ignored() {
        for s in ["", "hello", "X=1\nY=2\nWidth=5\nHeight=5\nScale=1\nMaximized=No", "X=1\nY=2\nWidth=abc\nHeight=900\nScale=1\nMaximized=No", "X=1\nY=2\nWidth=1400\nHeight=900\nScale=NaN\nMaximized=No", "X=-2147483648\nY=2\nWidth=1400\nHeight=900\nScale=1\nMaximized=No"] {
            assert_eq!(Place::from_text(s), None, "{s}");
        }
    }
}
