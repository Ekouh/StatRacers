//! The few things that need Windows itself: monitors, window position, icons and the dark title bar.
use statracers::storage::place::{Place, Screen};
use windows_sys::Win32::{
    Foundation::{HWND, LPARAM, RECT},
    Graphics::{Dwm::DwmSetWindowAttribute, Gdi::{EnumDisplayMonitors, GetMonitorInfoW, HDC, HMONITOR, MONITORINFO}},
    System::LibraryLoader::GetModuleHandleW,
    UI::{
        HiDpi::{GetDpiForMonitor, GetDpiForWindow, GetSystemMetricsForDpi, MDT_EFFECTIVE_DPI},
        WindowsAndMessaging::{
            GetWindowPlacement, GetWindowRect, IsIconic, IsWindow, IsZoomed, LoadImageW, SendMessageW, SetWindowPos, ICON_BIG, ICON_SMALL, IMAGE_ICON,
            LR_DEFAULTCOLOR, SM_CXICON, SM_CXSMICON, SM_CYICON, SM_CYSMICON, SWP_NOACTIVATE, SWP_NOZORDER, WINDOWPLACEMENT, WM_SETICON,
        },
    },
};

unsafe extern "system" fn add_screen(m: HMONITOR, _: HDC, _: *mut RECT, list: LPARAM) -> i32 {
    let mut i: MONITORINFO = std::mem::zeroed();
    i.cbSize = std::mem::size_of::<MONITORINFO>() as u32;
    if GetMonitorInfoW(m, &mut i) != 0 {
        let (mut dx, mut dy) = (96, 96);
        GetDpiForMonitor(m, MDT_EFFECTIVE_DPI, &mut dx, &mut dy);
        let r = i.rcWork;
        let s = Screen { x: r.left, y: r.top, w: r.right - r.left, h: r.bottom - r.top, scale: dx.max(48) as f32 / 96.0 };
        let list = &mut *(list as *mut Vec<Screen>);
        // the main monitor goes first
        if i.dwFlags & 1 != 0 { list.insert(0, s) } else { list.push(s) }
    }
    1
}

pub fn screens() -> Vec<Screen> {
    let mut list: Vec<Screen> = vec![];
    // SAFETY: the list outlives the call, and Windows runs `add_screen` before it returns
    unsafe { EnumDisplayMonitors(std::ptr::null_mut(), std::ptr::null(), Some(add_screen), std::ptr::from_mut(&mut list) as LPARAM); }
    list
}

/// StatRacers icons for the title bar and taskbar, and a dark frame in the interface's own grey.
pub fn dress(window: isize) {
    let h = window as HWND;
    // SAFETY: plain calls on our own window; every pointer is to a local that outlives the call
    unsafe {
        let dpi = GetDpiForWindow(h).max(48);
        let app = GetModuleHandleW(std::ptr::null());
        // icons 1 and 2 are put into the program by build.rs: 1 on a dark tile, 2 see-through
        for (id, kind, w, tall) in [(1_usize, ICON_BIG, SM_CXICON, SM_CYICON), (2, ICON_SMALL, SM_CXSMICON, SM_CYSMICON)] {
            let icon = LoadImageW(app, id as *const u16, IMAGE_ICON, GetSystemMetricsForDpi(w, dpi), GetSystemMetricsForDpi(tall, dpi), LR_DEFAULTCOLOR);
            if !icon.is_null() { SendMessageW(h, WM_SETICON, kind as usize, icon as isize); }
        }
        // 20: dark frame (Windows 10 and 11). 34, 35, 36: border, title bar and title text colours (Windows 11).
        // Older versions ignore what they do not know. Colours are 0x00BBGGRR.
        for (what, value) in [(20, 1_u32), (34, 0x0036_3636), (35, 0x0016_1616), (36, 0x00E6_E6E6)] {
            DwmSetWindowAttribute(h, what, std::ptr::from_ref(&value).cast(), 4);
        }
    }
}

pub fn move_to(window: isize, p: Place) {
    // twice: moving to a monitor with another display scale makes Windows resize the window once
    // SAFETY: a plain call on our own window
    for _ in 0..2 { unsafe { SetWindowPos(window as HWND, std::ptr::null_mut(), p.x, p.y, p.w, p.h, SWP_NOZORDER | SWP_NOACTIVATE); } }
}

/// Where the window is now. Maximized keeps the last ordinary size; minimized reports nothing new.
pub fn place(window: isize, last: Option<Place>) -> Option<Place> {
    let h = window as HWND;
    // SAFETY: plain calls on our own window; the structures are locals of the size Windows expects
    unsafe {
        if IsWindow(h) == 0 { return None; }
        if IsIconic(h) != 0 { return last; }
        let scale = GetDpiForWindow(h).max(48) as f32 / 96.0;
        let from = |r: RECT, maximized| Place { x: r.left, y: r.top, w: r.right - r.left, h: r.bottom - r.top, scale, maximized };
        if IsZoomed(h) != 0 {
            if let Some(p) = last { return Some(Place { maximized: true, ..p }); }
            // started maximized: ask Windows for the size it will return to
            let mut w: WINDOWPLACEMENT = std::mem::zeroed();
            w.length = std::mem::size_of::<WINDOWPLACEMENT>() as u32;
            return (GetWindowPlacement(h, &mut w) != 0).then(|| from(w.rcNormalPosition, true));
        }
        let mut r: RECT = std::mem::zeroed();
        (GetWindowRect(h, &mut r) != 0).then(|| from(r, false))
    }
}
