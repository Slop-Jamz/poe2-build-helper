//! Hotkeys that work while the game has the keyboard, the clipboard, and the window itself.
//!
//! The clipboard is read once for each press of the refresh or screenshot key and at no other time, which is
//! what the game's rules for tools ask. On the stash page the screenshot key reads the screen once instead. Nothing here touches the game or sends it any input.

pub const KEYS: [&str; 16] = ["F1", "F2", "F3", "F4", "F5", "F6", "F7", "F8", "F9", "F10", "F11", "Ctrl+F5", "Ctrl+F6", "Ctrl+F7", "Ctrl+F8", "Ctrl+F9"];

#[derive(Debug)]
#[cfg_attr(not(windows), allow(dead_code))]
pub enum Event {
    /// The refresh key, with the text on the clipboard.
    Refresh(Option<String>),
    /// The screenshot key, with the picture on the clipboard as a JPEG.
    Shot(Option<Vec<u8>>),
    /// The screenshot key on the stash page, with a picture of the left of the game, where the stash is.
    Tab(Result<Tab, String>),
    /// A key another program already has.
    Taken(String),
}

/// What a picture of a stash tab gave.
#[derive(Debug)]
pub struct Tab {
    /// What is on it, if everything on that kind of tab has its own place.
    pub read: Option<crate::slots::Read>,
    /// What Claude has to look at: the whole tab, or only the slots that take anything.
    pub picture: Option<Vec<u8>>,
}

/// Whether the stash page is the one that is open, shown or not.
pub static STASH: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// The text on the clipboard.
pub fn text() -> Option<String> { arboard::Clipboard::new().ok()?.get_text().ok() }

/// The picture on the clipboard, ready to send.
pub fn picture() -> Option<Vec<u8>> {
    let i = arboard::Clipboard::new().ok()?.get_image().ok()?;
    crate::chat::shot(i.width, i.height, i.bytes.into_owned())
}

/// How much of the game's width to keep: half, which has all of the stash and none of the inventory, or more if it is narrow.
#[cfg_attr(not(windows), allow(dead_code))]
fn stash_width(w: i32, h: i32) -> i32 { (w / 2).max(h * 3 / 4).min(w) }

/// A picture as Windows gives it: blue, green, red and nothing.
type Screen = (usize, usize, Vec<u8>);

#[cfg_attr(not(windows), allow(dead_code))]
fn not_black((w, h, px): Screen) -> Result<Screen, String> {
    // What Windows gives for a game that has the screen to itself
    if px.chunks_exact(4).all(|p| p[..3].iter().all(|c| *c < 8)) { return Err("The picture came out black. Set the game's display mode to Windowed Fullscreen, or copy one with Win+Shift+S and press Add copied.".into()); }
    Ok((w, h, px))
}

/// Counts what has its own place, and makes a picture of the rest.
#[cfg_attr(not(windows), allow(dead_code))]
fn from_screen((w, h, mut px): Screen) -> Result<Tab, String> {
    let read = crate::slots::read(&crate::slots::Picture { w, h, px: &px });
    let part = match &read { Some(r) => match r.free() { Some(p) => Some(p), None => return Ok(Tab { read, picture: None }) }, None => None };
    for p in px.chunks_exact_mut(4) { p.swap(0, 2); p[3] = 255; }
    let picture = match part {
        Some([x, y, pw, ph]) => image::RgbaImage::from_raw(w as u32, h as u32, px).and_then(|i| {
            let i = image::imageops::crop_imm(&i, x as u32, y as u32, pw as u32, ph as u32).to_image();
            let i = image::imageops::resize(&i, i.width() * 2, i.height() * 2, image::imageops::FilterType::CatmullRom);
            crate::chat::shot(i.width() as usize, i.height() as usize, i.into_raw())
        }),
        None => crate::chat::shot(w, h, px),
    };
    picture.map(|p| Tab { read, picture: Some(p) }).ok_or_else(|| "Couldn't make a picture of the game.".into())
}

#[cfg(test)]
#[test]
fn a_tab_is_cut_out_and_checked() {
    assert_eq!([(2560, 1440), (3440, 1440), (1024, 768), (600, 900)].map(|(w, h)| stash_width(w, h)), [1280, 1720, 576, 600]);
    assert!(not_black((20, 20, vec![0; 1600])).unwrap_err().contains("black"));
    let red = image::load_from_memory(&from_screen(not_black((20, 20, [0, 0, 250, 0].repeat(400))).unwrap()).unwrap().picture.unwrap()).unwrap().to_rgb8();
    assert!(red.get_pixel(5, 5)[0] > 200 && red.get_pixel(5, 5)[2] < 50);
}

#[cfg(windows)]
mod imp {
    use super::Event;
    use std::sync::mpsc::{Receiver, Sender, channel};
    use windows::Win32::Foundation::{HGLOBAL, HWND, LPARAM, WPARAM};
    use windows::Win32::System::DataExchange::{CloseClipboard, GetClipboardData, OpenClipboard};
    use windows::Win32::System::Memory::{GlobalLock, GlobalSize, GlobalUnlock};
    use windows::Win32::System::Ole::CF_UNICODETEXT;
    use windows::Win32::System::Threading::GetCurrentThreadId;
    use windows::Win32::UI::Input::KeyboardAndMouse::{HOT_KEY_MODIFIERS, MOD_CONTROL, MOD_NOREPEAT, RegisterHotKey, UnregisterHotKey};
    use windows::Win32::UI::Shell::ShellExecuteW;
    use windows::Win32::UI::WindowsAndMessaging::*;
    use windows::core::{HSTRING, w};

    const REBIND: u32 = WM_APP + 1;
    const REFRESH: i32 = 1;
    const HIDE: i32 = 2;
    const SHOT: i32 = 3;

    pub struct Keys { thread: u32, binds: Sender<[String; 3]>, pub events: Receiver<Event>, window: isize }

    fn window(h: isize) -> HWND { HWND(h as *mut _) }

    impl Keys {
        /// `shown` is called when the show key is pressed, just before the window appears.
        pub fn start(h: isize, all: [&str; 3], shown: impl Fn() + Send + 'static, wake: impl Fn() + Send + 'static) -> Keys {
            let (tx, events) = channel();
            let (binds, new_binds) = channel::<[String; 3]>();
            let (id_tx, id_rx) = channel();
            binds.send(all.map(String::from)).ok();
            std::thread::spawn(move || unsafe {
                let mut msg = MSG::default();
                // Makes the message queue, so REBIND can't arrive before there is one
                let _ = PeekMessageW(&mut msg, None, 0, 0, PM_NOREMOVE);
                id_tx.send(GetCurrentThreadId()).ok();
                bind(&new_binds, &tx);
                wake();
                while GetMessageW(&mut msg, None, 0, 0).0 > 0 {
                    match (msg.message, msg.wParam.0 as i32) {
                        (REBIND, _) => bind(&new_binds, &tx),
                        (WM_HOTKEY, REFRESH) => { tx.send(Event::Refresh(clipboard())).ok(); show(h); }
                        (WM_HOTKEY, SHOT) if super::STASH.load(std::sync::atomic::Ordering::Relaxed) => {
                            // Out of the picture for a moment, unless it was hidden. Then it stays so, and a sound says it worked
                            let seen = IsWindowVisible(window(h)).as_bool();
                            if seen { hide(h); std::thread::sleep(std::time::Duration::from_millis(120)); }
                            let r = tab(h);
                            if seen || r.is_err() { show(h); } else { let _ = windows::Win32::System::Diagnostics::Debug::MessageBeep(MB_OK); }
                            tx.send(Event::Tab(r.and_then(super::from_screen))).ok();
                        }
                        (WM_HOTKEY, SHOT) => { tx.send(Event::Shot(super::picture())).ok(); show(h); }
                        (WM_HOTKEY, HIDE) => if IsWindowVisible(window(h)).as_bool() { super::imp::hide(h) } else { shown(); show(h) },
                        _ => continue,
                    }
                    wake();
                }
            });
            Keys { thread: id_rx.recv().unwrap_or(0), binds, events, window: h }
        }
        pub fn rebind(&self, all: [&str; 3]) {
            self.binds.send(all.map(String::from)).ok();
            unsafe { let _ = PostThreadMessageW(self.thread, REBIND, WPARAM(0), LPARAM(0)); }
        }
        pub fn hide(&self) { hide(self.window); }
    }

    unsafe fn bind(binds: &Receiver<[String; 3]>, tx: &Sender<Event>) {
        let Some([refresh, hide, shot]) = binds.try_iter().last() else { return };
        for (id, key) in [(REFRESH, refresh), (HIDE, hide), (SHOT, shot)] {
            unsafe {
                let _ = UnregisterHotKey(None, id);
                let (mods, f) = match key.strip_prefix("Ctrl+") { Some(k) => (MOD_CONTROL, k.to_string()), None => (HOT_KEY_MODIFIERS(0), key.clone()) };
                let Some(n) = f.strip_prefix('F').and_then(|n| n.parse::<u32>().ok()) else { continue };
                // VK_F1 is 0x70
                if RegisterHotKey(None, id, mods | MOD_NOREPEAT, 0x6F + n).is_err() { tx.send(Event::Taken(key)).ok(); }
            }
        }
    }

    /// Without taking the keyboard away from the game.
    pub fn show(h: isize) {
        unsafe {
            let _ = ShowWindow(window(h), SW_SHOWNOACTIVATE);
            let _ = SetWindowPos(window(h), Some(HWND_TOPMOST), 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE);
        }
    }
    pub fn hide(h: isize) { unsafe { let _ = ShowWindow(window(h), SW_HIDE); } }

    /// Where the window is and where its screen is, but for the taskbar, as left, top, right and bottom in pixels.
    pub fn place(h: isize) -> Option<([i32; 4], [i32; 4])> {
        use windows::Win32::Foundation::RECT;
        use windows::Win32::Graphics::Gdi::{GetMonitorInfoW, MONITOR_DEFAULTTONEAREST, MONITORINFO, MonitorFromWindow};
        let side = |r: RECT| [r.left, r.top, r.right, r.bottom];
        let (mut r, mut m) = (RECT::default(), MONITORINFO { cbSize: size_of::<MONITORINFO>() as u32, ..Default::default() });
        unsafe { GetWindowRect(window(h), &mut r).ok()?; GetMonitorInfoW(MonitorFromWindow(window(h), MONITOR_DEFAULTTONEAREST), &mut m).ok().ok()?; }
        Some((side(r), side(m.rcWork)))
    }

    /// The left of the game's window, which is where it shows the stash. Only while the game is what the player sees.
    fn tab(own: isize) -> Result<super::Screen, String> {
        use windows::Win32::Foundation::{POINT, RECT};
        use windows::Win32::Graphics::Gdi::*;
        unsafe {
            let game = FindWindowW(None, w!("Path of Exile 2")).map_err(|_| "Couldn't find the game. Start it, open your stash and try again.".to_string())?;
            let front = GetForegroundWindow();
            // Right after this window hides there can be no window in front at all
            if IsIconic(game).as_bool() || (front != game && front != window(own) && !front.is_invalid()) { return Err("Another window is in front of the game. Click into the game and try again.".into()); }
            let (mut r, mut at) = (RECT::default(), POINT::default());
            let _ = GetClientRect(game, &mut r);
            let _ = ClientToScreen(game, &mut at);
            let (w, h) = (super::stash_width(r.right, r.bottom), r.bottom);
            if w < 100 || h < 100 { return Err("The game's window is too small to take a picture of.".into()); }
            let screen = GetDC(None);
            let dc = CreateCompatibleDC(Some(screen));
            let info = BITMAPINFO { bmiHeader: BITMAPINFOHEADER { biSize: size_of::<BITMAPINFOHEADER>() as u32, biWidth: w, biHeight: -h, biPlanes: 1, biBitCount: 32, ..Default::default() }, ..Default::default() };
            let (mut bits, mut px) = (std::ptr::null_mut(), None);
            if let Ok(map) = CreateDIBSection(Some(dc), &info, DIB_RGB_COLORS, &mut bits, None, 0) {
                let old = SelectObject(dc, map.into());
                if BitBlt(dc, 0, 0, w, h, Some(screen), at.x, at.y, SRCCOPY).is_ok() {
                    let _ = GdiFlush();
                    px = Some(std::slice::from_raw_parts(bits as *const u8, (w * h * 4) as usize).to_vec());
                }
                SelectObject(dc, old);
                let _ = DeleteObject(map.into());
            }
            let _ = DeleteDC(dc);
            ReleaseDC(None, screen);
            super::not_black((w as usize, h as usize, px.ok_or("Windows didn't allow a picture of the game. Copy one with Win+Shift+S and press Add copied.")?))
        }
    }

    fn clipboard() -> Option<String> {
        unsafe {
            // Another program may be holding it for a moment
            if !(0..5).any(|_| OpenClipboard(None).is_ok() || { std::thread::sleep(std::time::Duration::from_millis(20)); false }) { return None; }
            let text = GetClipboardData(CF_UNICODETEXT.0 as u32).ok().and_then(|h| {
                let mem = HGLOBAL(h.0);
                let p = GlobalLock(mem) as *const u16;
                if p.is_null() { return None; }
                let all = std::slice::from_raw_parts(p, GlobalSize(mem) / 2);
                let text = String::from_utf16_lossy(all.split(|c| *c == 0).next().unwrap_or(&[]));
                let _ = GlobalUnlock(mem);
                Some(text)
            });
            let _ = CloseClipboard();
            text
        }
    }

    pub fn open_page(url: &str) -> bool {
        unsafe { ShellExecuteW(None, w!("open"), &HSTRING::from(url), None, None, SW_SHOWNORMAL).0 as usize > 32 }
    }
}

/// Elsewhere the window runs without hotkeys, which is enough to work on it.
#[cfg(not(windows))]
mod imp {
    use super::Event;
    use std::sync::mpsc::{Receiver, channel};
    pub struct Keys { pub events: Receiver<Event> }
    impl Keys {
        pub fn start(_: isize, _: [&str; 3], _: impl Fn() + Send + 'static, _: impl Fn() + Send + 'static) -> Keys { Keys { events: channel().1 } }
        pub fn rebind(&self, _: [&str; 3]) {}
        pub fn hide(&self) {}
    }
    pub fn open_page(_: &str) -> bool { false }
    pub fn place(_: isize) -> Option<([i32; 4], [i32; 4])> { None }
}

pub use imp::{Keys, open_page, place};
#[cfg(windows)]
pub use imp::show;
