//! The widget that stands in for the window while it is hidden: a medallion or a book. A click brings the window back,
//! and it can be dragged anywhere. Like the shadow it is a window of its own that Windows blends over the game. It never takes the
//! keyboard, looks at nothing on the screen, and draws only when it changes.

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Kind { Medallion, Book }

impl Kind {
    /// As the setting's value, and the name to show.
    pub const ALL: [(Kind, &str, &str); 2] = [(Kind::Medallion, "medallion", "Medallion"), (Kind::Book, "book", "Book")];
    /// None for no widget.
    pub fn named(id: &str) -> Option<Kind> { Kind::ALL.iter().find(|k| k.1 == id).map(|k| k.0) }
    /// `n` pixels wide, ready for Windows. Brighter with the mouse `over` it.
    fn picture(self, gold: bool, n: usize, over: bool) -> Vec<u32> { match self { Kind::Medallion => crate::skin::medal(gold, n, over), Kind::Book => crate::skin::book(gold, n, over) } }
}

/// The least and most size, in percent.
pub const SIZES: (u16, u16) = (50, 300);
/// How wide it is at 100%, with its shadow.
const WIDE: f32 = 60.0;

/// Where it goes so that all of it is on a screen, given as left, top, right and bottom.
fn kept(at: (i32, i32), wide: i32, screen: [i32; 4]) -> (i32, i32) {
    (at.0.min(screen[2] - wide).max(screen[0]), at.1.min(screen[3] - wide).max(screen[1]))
}

#[cfg(windows)]
mod imp {
    use super::{Kind, SIZES, WIDE, kept};
    use crate::settings;
    use std::cell::{Cell, RefCell};
    use windows::Win32::Foundation::{HWND, LPARAM, LRESULT, POINT, RECT, WPARAM};
    use windows::Win32::Graphics::Gdi::{GetMonitorInfoW, MONITOR_DEFAULTTONEAREST, MONITORINFO, MonitorFromPoint};
    use windows::Win32::UI::HiDpi::GetDpiForWindow;
    use windows::Win32::UI::Input::KeyboardAndMouse::{ReleaseCapture, SetCapture, TME_LEAVE, TRACKMOUSEEVENT, TrackMouseEvent};
    use windows::Win32::UI::Shell::{DefSubclassProc, SetWindowSubclass};
    use windows::Win32::UI::WindowsAndMessaging::*;
    use windows::core::w;

    const LOOK: u32 = WM_APP + 7;
    const LEFT: u32 = 0x02A3;
    const FILE: &str = "widget.json";

    // Everything here happens on the window's own thread
    thread_local! {
        static MAIN: Cell<HWND> = const { Cell::new(HWND(std::ptr::null_mut())) };
        static CHARM: Cell<HWND> = const { Cell::new(HWND(std::ptr::null_mut())) };
        static KIND: Cell<Option<Kind>> = const { Cell::new(None) };
        /// Gold or bronze, and the size in percent.
        static WORN: Cell<(bool, u16)> = const { Cell::new((false, 100)) };
        /// What it was last drawn as: which one, gold, pixels, and whether the mouse is over it.
        static DRAWN: Cell<(Option<Kind>, bool, i32, bool)> = const { Cell::new((None, false, 0, false)) };
        /// The window has been on the screen. Before that it is only starting.
        static SEEN: Cell<bool> = const { Cell::new(false) };
        /// Its size is being chosen, so it shows beside the window too.
        static TRYING: Cell<bool> = const { Cell::new(false) };
        static OVER: Cell<bool> = const { Cell::new(false) };
        /// Where the player put it.
        static PLACE: Cell<Option<(i32, i32)>> = const { Cell::new(None) };
        /// Where on it the button went down, and whether it has been dragged since.
        static HELD: Cell<Option<((i32, i32), bool)>> = const { Cell::new(None) };
        static OPEN: RefCell<Option<Box<dyn Fn()>>> = const { RefCell::new(None) };
    }

    /// `open` is called when it is clicked, just before the window appears.
    pub fn start(h: isize, open: impl Fn() + 'static) {
        if h == 0 { return; }
        let h = HWND(h as *mut _);
        MAIN.set(h);
        OPEN.set(Some(Box::new(open)));
        PLACE.set(settings::open(FILE, |t| serde_json::from_slice(t).ok()));
        unsafe {
            let ex = WS_EX_LAYERED | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE | WS_EX_TOPMOST;
            let Ok(c) = CreateWindowExW(ex, w!("STATIC"), w!("PoE 2 Build Helper widget"), WS_POPUP, 0, 0, 0, 0, None, None, None, None) else { return };
            CHARM.set(c);
            let _ = SetWindowSubclass(c, Some(charm), 1, 0);
            let _ = SetWindowSubclass(h, Some(watch), 3, 0);
        }
    }
    pub fn set(kind: Option<Kind>, gold: bool, scale: u16) { if (kind, (gold, scale)) != (KIND.replace(kind), WORN.replace((gold, scale))) { look(); } }
    /// Shows it while the window is there, to see how large it is.
    pub fn preview(on: bool) { if TRYING.replace(on) != on { look(); } }

    /// Hides or shows it a little later. By then a window that was hidden to be closed is gone.
    fn look() { let c = CHARM.get(); if !c.is_invalid() { unsafe { let _ = PostMessageW(Some(c), LOOK, WPARAM(0), LPARAM(0)); } } }

    unsafe extern "system" fn watch(h: HWND, msg: u32, w: WPARAM, l: LPARAM, _: usize, _: usize) -> LRESULT {
        let r = unsafe { DefSubclassProc(h, msg, w, l) };
        match msg {
            WM_WINDOWPOSCHANGED => look(),
            WM_DESTROY => { let c = CHARM.replace(HWND::default()); if !c.is_invalid() { unsafe { let _ = DestroyWindow(c); } } }
            _ => {}
        }
        r
    }

    fn screen(at: (i32, i32)) -> [i32; 4] {
        let mut m = MONITORINFO { cbSize: size_of::<MONITORINFO>() as u32, ..Default::default() };
        unsafe { let _ = GetMonitorInfoW(MonitorFromPoint(POINT { x: at.0, y: at.1 }, MONITOR_DEFAULTTONEAREST), &mut m); }
        let r = m.rcMonitor;
        [r.left, r.top, r.right, r.bottom]
    }

    fn update(c: HWND) {
        let h = MAIN.get();
        unsafe {
            let hidden = !IsWindowVisible(h).as_bool() || IsIconic(h).as_bool();
            if !hidden { SEEN.set(true); }
            if !hidden && !TRYING.get() || KIND.get().is_none() || !SEEN.get() {
                HELD.set(None);
                OVER.set(false);
                let _ = ShowWindow(c, SW_HIDE);
                return;
            }
            // Until it is moved it stands where the corner of the window was
            let at = PLACE.get().unwrap_or_else(|| {
                let mut p = WINDOWPLACEMENT { length: size_of::<WINDOWPLACEMENT>() as u32, ..Default::default() };
                let _ = GetWindowPlacement(h, &mut p);
                let mut r = RECT::default();
                if IsIconic(h).as_bool() || GetWindowRect(h, &mut r).is_err() { r = p.rcNormalPosition; }
                (r.left, r.top)
            });
            draw(c);
            let (x, y) = kept(at, DRAWN.get().2, screen(at));
            let _ = SetWindowPos(c, Some(HWND_TOPMOST), x, y, 0, 0, SWP_NOSIZE | SWP_NOACTIVATE | SWP_SHOWWINDOW);
        }
    }

    fn draw(c: HWND) {
        let Some(kind) = KIND.get() else { return };
        let (gold, scale) = WORN.get();
        let wide = (WIDE * scale.clamp(SIZES.0, SIZES.1) as f32 / 100.0 * unsafe { GetDpiForWindow(MAIN.get()) }.max(96) as f32 / 96.0).round() as i32;
        let now = (Some(kind), gold, wide, OVER.get());
        if now != DRAWN.get() && unsafe { crate::shadow::blend(c, (wide, wide), &kind.picture(gold, wide as usize, now.3)) } { DRAWN.set(now); }
    }

    unsafe extern "system" fn charm(c: HWND, msg: u32, w: WPARAM, l: LPARAM, _: usize, _: usize) -> LRESULT {
        // The mouse on it, which may be past its edge while it is held
        let at = || (l.0 as i16 as i32, (l.0 >> 16) as i16 as i32);
        unsafe {
            match msg {
                LOOK => update(c),
                WM_NCHITTEST => return LRESULT(HTCLIENT as isize),
                WM_MOUSEACTIVATE => return LRESULT(MA_NOACTIVATE as isize),
                WM_SETCURSOR => { if let Ok(hand) = LoadCursorW(None, IDC_HAND) { SetCursor(Some(hand)); } return LRESULT(1); }
                WM_LBUTTONDOWN => { HELD.set(Some((at(), false))); SetCapture(c); }
                WM_MOUSEMOVE => {
                    if !OVER.replace(true) {
                        let _ = TrackMouseEvent(&mut TRACKMOUSEEVENT { cbSize: size_of::<TRACKMOUSEEVENT>() as u32, dwFlags: TME_LEAVE, hwndTrack: c, dwHoverTime: 0 });
                        draw(c);
                    }
                    let (Some((from, dragged)), (x, y)) = (HELD.get(), at()) else { return LRESULT(0) };
                    let (dx, dy) = (x - from.0, y - from.1);
                    // A hand that shakes a little still clicks
                    if !dragged && dx.abs() <= GetSystemMetrics(SM_CXDRAG) && dy.abs() <= GetSystemMetrics(SM_CYDRAG) { return LRESULT(0); }
                    HELD.set(Some((from, true)));
                    let mut r = RECT::default();
                    if GetWindowRect(c, &mut r).is_ok() { let _ = SetWindowPos(c, None, r.left + dx, r.top + dy, 0, 0, SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE); }
                }
                LEFT => { OVER.set(false); draw(c); }
                WM_LBUTTONUP => {
                    let held = HELD.take();
                    let _ = ReleaseCapture();
                    match held {
                        Some((_, false)) => { OPEN.with_borrow(|o| if let Some(o) = o { o(); }); crate::keys::show(MAIN.get().0 as isize); }
                        Some(_) => drop_it(c),
                        None => {}
                    }
                }
                // Something else took the mouse
                WM_CAPTURECHANGED => if let Some((_, true)) = HELD.take() { drop_it(c); },
                _ => return DefSubclassProc(c, msg, w, l),
            }
        }
        LRESULT(0)
    }

    /// Stays where it was let go, also after a restart.
    fn drop_it(c: HWND) {
        let mut r = RECT::default();
        if unsafe { GetWindowRect(c, &mut r) }.is_err() { return; }
        // The screen it is on is the one with its middle
        let wide = r.right - r.left;
        let at = kept((r.left, r.top), wide, screen((r.left + wide / 2, r.top + wide / 2)));
        PLACE.set(Some(at));
        // It still works from here until the program is closed
        let _ = settings::write(FILE, &serde_json::to_vec(&at).unwrap_or_default());
        unsafe { let _ = SetWindowPos(c, None, at.0, at.1, 0, 0, SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE); }
    }
}

#[cfg(not(windows))]
mod imp {
    pub fn start(_: isize, _: impl Fn() + 'static) {}
    pub fn set(_: Option<super::Kind>, _: bool, _: u16) {}
    pub fn preview(_: bool) {}
}
pub use imp::{preview, set, start};

#[cfg(test)]
#[test]
fn it_stays_on_the_screen() {
    let screen = [0, 0, 1920, 1080];
    assert_eq!(kept((300, 200), 60, screen), (300, 200));
    assert_eq!(kept((1900, 1070), 60, screen), (1860, 1020));
    assert_eq!(kept((-30, -5), 60, screen), (0, 0));
    // A screen to the left of the first
    assert_eq!(kept((-1950, 40), 60, [-1920, 0, 0, 1080]), (-1920, 40));
}

#[cfg(test)]
#[test]
fn they_are_solid_and_light_up() {
    for (kind, gold, stone) in Kind::ALL.iter().flat_map(|k| [(k.0, true, 8), (k.0, false, 16)]) {
        let (rest, over) = (kind.picture(gold, 60, false), kind.picture(gold, 60, true));
        let at = |p: &[u32], x: usize, y: usize| p[y * 60 + x];
        assert_eq!((rest.len(), at(&rest, 0, 0), at(&rest, 59, 0)), (3600, 0, 0));
        let mid = at(&rest, 30, 29);
        assert_eq!(mid >> 24, 255);
        // The medallion has a stone in the middle, and the book is brown there
        if kind == Kind::Medallion { assert!((0..24).step_by(8).all(|s| s == stone || mid >> s & 255 < mid >> stone & 255), "{mid:x}"); }
        else { assert!(mid >> 16 & 255 > mid >> 8 & 255 && mid >> 8 & 255 > mid & 255, "{mid:x}"); }
        let sum = |p: &[u32]| p.iter().map(|c| (c >> 16 & 255) + (c >> 8 & 255) + (c & 255)).sum::<u32>();
        assert!(sum(&over) > sum(&rest));
        // Windows wants every color no brighter than how solid it is
        assert!(over.iter().all(|c| (0..24).step_by(8).all(|s| c >> s & 255 <= c >> 24)));
    }
}
