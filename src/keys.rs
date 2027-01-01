//! Hotkeys that work while the game has the keyboard, the clipboard, and the window itself.
//!
//! The clipboard is read once for each press of the refresh or screenshot key and at no other time, which is
//! what the game's rules for tools ask. Nothing here touches the game or sends it any input.

pub const KEYS: [&str; 16] = ["F1", "F2", "F3", "F4", "F5", "F6", "F7", "F8", "F9", "F10", "F11", "Ctrl+F5", "Ctrl+F6", "Ctrl+F7", "Ctrl+F8", "Ctrl+F9"];

#[derive(Debug)]
#[cfg_attr(not(windows), allow(dead_code))]
pub enum Event {
    /// The refresh key, with the text on the clipboard.
    Refresh(Option<String>),
    /// The screenshot key, with the picture on the clipboard as a JPEG.
    Shot(Option<Vec<u8>>),
    /// A key another program already has.
    Taken(String),
}

/// The text on the clipboard.
pub fn text() -> Option<String> { arboard::Clipboard::new().ok()?.get_text().ok() }

/// The picture on the clipboard, ready to send.
pub fn picture() -> Option<Vec<u8>> {
    let i = arboard::Clipboard::new().ok()?.get_image().ok()?;
    crate::chat::shot(i.width, i.height, i.bytes.into_owned())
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
