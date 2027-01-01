//! Only one copy of the program at a time, since two would write over each other's chats, settings and progress.
//! Opening it again brings up the window that is already there.

/// Keeps a name for the folder the files are in, so that copies with folders of their own don't get in each other's way.
#[cfg_attr(not(windows), allow(dead_code))]
fn name(dir: &std::path::Path) -> String {
    let dir = std::fs::canonicalize(dir).unwrap_or_else(|_| dir.into()).to_string_lossy().to_lowercase();
    // FNV-1a, which is the same in every version of the program
    let n = dir.bytes().fold(0xcbf29ce484222325u64, |h, b| (h ^ b as u64).wrapping_mul(0x100000001b3));
    format!("Local\\poe2-build-helper-{n:016x}")
}

#[cfg(windows)]
mod imp {
    use std::sync::atomic::{AtomicIsize, Ordering::Relaxed};
    use std::sync::OnceLock;
    use windows::Win32::Foundation::{CloseHandle, ERROR_ALREADY_EXISTS, GetLastError, HANDLE, WAIT_OBJECT_0};
    use windows::Win32::System::Threading::{CreateEventW, INFINITE, SetEvent, WaitForSingleObject};
    use windows::core::HSTRING;

    static WINDOW: AtomicIsize = AtomicIsize::new(0);
    static SHOWN: OnceLock<Box<dyn Fn() + Send + Sync>> = OnceLock::new();

    /// Whether this is the only copy. If not, the other one has shown its window.
    pub fn only() -> bool {
        let dir = crate::settings::dir();
        std::fs::create_dir_all(&dir).ok();
        let name = super::name(&dir);
        let event = |what: &str| unsafe { CreateEventW(None, false, false, &HSTRING::from(format!("{name}-{what}"))) };
        // The other one may be closing right now, and then this one takes its place
        let mut heard = false;
        for _ in 0..10 {
            let Ok(call) = event("call") else { return true };
            let first = unsafe { GetLastError() } != ERROR_ALREADY_EXISTS;
            let Ok(answer) = event("answer") else { return true };
            if first {
                let (call, answer) = (call.0 as isize, answer.0 as isize);
                std::thread::spawn(move || unsafe {
                    while WaitForSingleObject(HANDLE(call as *mut _), INFINITE) == WAIT_OBJECT_0 {
                        // Without a window yet, it is about to appear by itself
                        let h = WINDOW.load(Relaxed);
                        if h < 0 { break; }
                        if h != 0 { if let Some(s) = SHOWN.get() { s(); } crate::keys::show(h); }
                        let _ = SetEvent(HANDLE(answer as *mut _));
                    }
                });
                return true;
            }
            let done = heard;
            if !done { heard = unsafe { let _ = SetEvent(call); WaitForSingleObject(answer, 500) == WAIT_OBJECT_0 }; }
            unsafe { let _ = CloseHandle(call); let _ = CloseHandle(answer); }
            if done { return false; }
            // It may have answered just as it was closed. Then it is gone in a moment
            if heard { std::thread::sleep(std::time::Duration::from_millis(800)); }
        }
        // It doesn't answer. Better two than none
        true
    }
    /// The window to bring up from now on. `shown` is called just before it appears.
    pub fn window(h: isize, shown: impl Fn() + Send + Sync + 'static) { SHOWN.set(Box::new(shown)).ok(); WINDOW.store(h, Relaxed); }
    /// The window is gone, so this copy doesn't answer any more.
    pub fn closing() { WINDOW.store(-1, Relaxed); }
}

#[cfg(not(windows))]
mod imp {
    pub fn only() -> bool { true }
    pub fn window(_: isize, _: impl Fn() + Send + Sync + 'static) {}
    pub fn closing() {}
}
pub use imp::{closing, only, window};

#[cfg(test)]
#[test]
fn each_folder_has_its_own_name() {
    let dir = std::env::temp_dir();
    assert_eq!(name(&dir), name(&dir.join(".")));
    assert_ne!(name(&dir), name(&dir.join("other")));
}
