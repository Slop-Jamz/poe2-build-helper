//! The shadow around the window. It is a window of its own that Windows blends over the game, because not
//! every graphics driver can show a see-through OpenGL window. Clicks go straight through it to the game.

/// How far the shadow reaches at 100% scale, and how far it falls.
const REACH: f32 = 26.0;
const DROP: f32 = 6.0;

/// How dark the shadow is around a window of this size, in pixels, on a picture `reach` larger on each side.
fn picture(w: usize, h: usize, scale: f32) -> (usize, usize, usize, Vec<u32>) {
    let reach = (REACH * scale).round() as usize;
    let (all_w, all_h) = (w + reach * 2, h + reach * 2);
    // A wide soft shadow and a tight dark one, each fading evenly across an edge
    let line = |len: usize, all: usize, soft: f32, drop: f32| -> Vec<f32> {
        let soft = soft * scale;
        let s = |t: f32| { let t = (t / (2.0 * soft) + 0.5).clamp(0.0, 1.0); t * t * (3.0 - 2.0 * t) };
        (0..all).map(|i| { let p = i as f32 + 0.5 - reach as f32 - drop * scale; s(p) * s(len as f32 - p) }).collect()
    };
    let (wide, tight) = (REACH - DROP, 7.0);
    let (x1, y1) = (line(w, all_w, wide, 0.0), line(h, all_h, wide, DROP));
    let (x2, y2) = (line(w, all_w, tight, 0.0), line(h, all_h, tight, DROP / 2.0));
    let mut px = vec![0; all_w * all_h];
    // Nothing well inside the window, which may be a little see-through itself
    let hole = reach + 8;
    for y in 0..all_h {
        for x in 0..all_w {
            if x >= hole && x + hole < all_w && y >= hole && y + hole < all_h { continue; }
            let clear = (1.0 - 0.62 * x1[x] * y1[y]) * (1.0 - 0.55 * x2[x] * y2[y]);
            px[y * all_w + x] = (((1.0 - clear) * 255.0) as u32) << 24;
        }
    }
    (reach, all_w, all_h, px)
}

#[cfg(windows)]
mod imp {
    use std::cell::Cell;
    use windows::Win32::Foundation::{COLORREF, HWND, LPARAM, LRESULT, POINT, RECT, SIZE, WPARAM};
    use windows::Win32::Graphics::Gdi::*;
    use windows::Win32::UI::HiDpi::GetDpiForWindow;
    use windows::Win32::UI::Shell::{DefSubclassProc, SetWindowSubclass};
    use windows::Win32::UI::WindowsAndMessaging::*;
    use windows::core::w;

    // Everything here happens on the window's own thread
    thread_local! {
        static ON: Cell<bool> = const { Cell::new(false) };
        static UNSEEN: Cell<bool> = const { Cell::new(false) };
        static SHADOW: Cell<HWND> = const { Cell::new(HWND(std::ptr::null_mut())) };
        /// The window size the shadow was drawn for.
        static DRAWN: Cell<(i32, i32)> = const { Cell::new((0, 0)) };
    }

    /// Follows the window wherever it goes from now on.
    pub fn start(h: isize, on: bool) {
        ON.set(on);
        if h != 0 { unsafe { let _ = SetWindowSubclass(HWND(h as *mut _), Some(watch), 1, 0); } }
    }
    /// Leaves the shadow out of pictures of the screen, for while its window is. A shadow alone looks broken.
    pub fn unseen(on: bool) {
        UNSEEN.set(on);
        hide(SHADOW.get());
    }
    fn hide(s: HWND) { if !s.is_invalid() { unsafe { let _ = SetWindowDisplayAffinity(s, if UNSEEN.get() { WDA_EXCLUDEFROMCAPTURE } else { WDA_NONE }); } } }

    pub fn set(h: isize, on: bool) {
        ON.set(on);
        if h != 0 { follow(HWND(h as *mut _)); }
    }

    unsafe extern "system" fn watch(h: HWND, msg: u32, w: WPARAM, l: LPARAM, _: usize, _: usize) -> LRESULT {
        let r = unsafe { DefSubclassProc(h, msg, w, l) };
        match msg {
            WM_WINDOWPOSCHANGED => follow(h),
            WM_DESTROY => { let s = SHADOW.replace(HWND::default()); if !s.is_invalid() { unsafe { let _ = DestroyWindow(s); } } }
            _ => {}
        }
        r
    }

    fn follow(h: HWND) {
        unsafe {
            let mut s = SHADOW.get();
            if !ON.get() || !IsWindowVisible(h).as_bool() || IsIconic(h).as_bool() {
                if !s.is_invalid() { let _ = ShowWindow(s, SW_HIDE); }
                return;
            }
            if s.is_invalid() {
                let ex = WS_EX_LAYERED | WS_EX_TRANSPARENT | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE | WS_EX_TOPMOST;
                let Ok(new) = CreateWindowExW(ex, w!("STATIC"), w!(""), WS_POPUP, 0, 0, 0, 0, None, None, None, None) else { return };
                s = new;
                SHADOW.set(s);
                hide(s);
                DRAWN.set((0, 0));
            }
            let mut r = RECT::default();
            if GetWindowRect(h, &mut r).is_err() { return; }
            let size = (r.right - r.left, r.bottom - r.top);
            let scale = GetDpiForWindow(h) as f32 / 96.0;
            if size != DRAWN.get() && draw(s, size, scale) { DRAWN.set(size); }
            let reach = (super::REACH * scale).round() as i32;
            let _ = SetWindowPos(s, Some(h), r.left - reach, r.top - reach, 0, 0, SWP_NOSIZE | SWP_NOACTIVATE | SWP_SHOWWINDOW);
        }
    }

    unsafe fn draw(s: HWND, (w, h): (i32, i32), scale: f32) -> bool {
        if w <= 0 || h <= 0 { return false; }
        let (_, w, h, px) = super::picture(w as usize, h as usize, scale);
        unsafe { blend(s, (w as i32, h as i32), &px) }
    }

    /// Gives a layered window its size and its picture, whose colors are already multiplied by how solid they are.
    pub unsafe fn blend(s: HWND, (w, h): (i32, i32), px: &[u32]) -> bool {
        unsafe {
            let dc = CreateCompatibleDC(None);
            let info = BITMAPINFO { bmiHeader: BITMAPINFOHEADER { biSize: size_of::<BITMAPINFOHEADER>() as u32, biWidth: w, biHeight: -h, biPlanes: 1, biBitCount: 32, ..Default::default() }, ..Default::default() };
            let mut bits = std::ptr::null_mut();
            let mut done = false;
            if let Ok(b) = CreateDIBSection(Some(dc), &info, DIB_RGB_COLORS, &mut bits, None, 0) {
                std::ptr::copy_nonoverlapping(px.as_ptr(), bits as *mut u32, px.len());
                let old = SelectObject(dc, b.into());
                let blend = BLENDFUNCTION { BlendOp: AC_SRC_OVER as u8, SourceConstantAlpha: 255, AlphaFormat: AC_SRC_ALPHA as u8, ..Default::default() };
                done = UpdateLayeredWindow(s, None, None, Some(&SIZE { cx: w, cy: h }), Some(dc), Some(&POINT::default()), COLORREF(0), Some(&blend), ULW_ALPHA).is_ok();
                SelectObject(dc, old);
                let _ = DeleteObject(b.into());
            }
            let _ = DeleteDC(dc);
            done
        }
    }
}

#[cfg(not(windows))]
mod imp {
    pub fn start(_: isize, _: bool) {}
    pub fn set(_: isize, _: bool) {}
    pub fn unseen(_: bool) {}
}
pub use imp::{set, start, unseen};
#[cfg(windows)]
pub use imp::blend;

#[cfg(test)]
#[test]
fn darkest_at_the_edge_and_gone_at_the_rim() {
    let (reach, w, h, px) = picture(300, 200, 1.0);
    let at = |x: usize, y: usize| px[y * w + x] >> 24;
    assert_eq!((w, h), (300 + reach * 2, 200 + reach * 2));
    assert!((0..w).all(|x| at(x, 0) < 6 && at(x, h - 1) < 6) && (0..h).all(|y| at(0, y) < 6 && at(w - 1, y) < 6), "no hard rim");
    assert!(at(w / 2, h - reach) > 110 && at(w / 2, h - reach) > at(w / 2, h - reach / 2), "fades outwards");
    assert!(at(w / 2, h - reach) > at(w / 2, reach - 1), "falls downwards");
    assert_eq!(at(w / 2, h / 2), 0);
}
