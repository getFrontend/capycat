//! Password field guard. A background thread asks Windows, through the
//! UI Automation accessibility API, whether the control with keyboard focus
//! is a password field (`IsPassword`; this also covers classic `ES_PASSWORD`
//! edit boxes). While it is, the UI thread drops every key event and the pet
//! covers its eyes.
//!
//! The thread never reads text, values or names of controls: only the
//! password flag. It never touches other processes' windows directly. To
//! stay light it asks only when the active window changed or while the user
//! is typing.

use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::time::{Duration, Instant};

use windows::Win32::System::Com::{
    CoCreateInstance, CoInitializeEx, CLSCTX_INPROC_SERVER, COINIT_MULTITHREADED,
};
use windows::Win32::UI::Accessibility::{CUIAutomation, IUIAutomation};
use windows_sys::Win32::Foundation::HWND;
use windows_sys::Win32::UI::WindowsAndMessaging::{GetForegroundWindow, PostMessageW};

/// True while a password field has focus.
pub static PASSWORD_FOCUS: AtomicBool = AtomicBool::new(false);
/// The guard runs only when enabled in the menu and the pet is listening.
pub static ENABLED: AtomicBool = AtomicBool::new(true);
/// Milliseconds since start of the last key press, written by the UI thread.
pub static LAST_KEY_MS: AtomicU64 = AtomicU64::new(0);

pub fn start(notify: HWND, message: u32, epoch: Instant) {
    let target = notify as usize;
    let _ = std::thread::Builder::new()
        .name("capycat-privacy".into())
        .spawn(move || unsafe { run(target, message, epoch) });
}

unsafe fn run(target: usize, message: u32, epoch: Instant) {
    let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
    let uia: Option<IUIAutomation> =
        CoCreateInstance(&CUIAutomation, None, CLSCTX_INPROC_SERVER).ok();
    let mut last_window: usize = 0;
    let mut last_ask = Instant::now() - Duration::from_secs(10);
    let mut is_password = false;

    loop {
        std::thread::sleep(Duration::from_millis(120));
        let enabled = ENABLED.load(Ordering::Relaxed);
        let window = GetForegroundWindow() as usize;

        if !enabled {
            is_password = false;
        } else if let Some(uia) = uia.as_ref() {
            let now_ms = epoch.elapsed().as_millis() as u64;
            let typing = now_ms.saturating_sub(LAST_KEY_MS.load(Ordering::Relaxed)) < 3000;
            let switched = window != last_window;
            if switched || (typing && last_ask.elapsed() >= Duration::from_millis(200)) {
                last_ask = Instant::now();
                is_password = uia
                    .GetFocusedElement()
                    .and_then(|el| el.CurrentIsPassword())
                    .map(|b| b.as_bool())
                    .unwrap_or(false);
            }
        }
        last_window = window;

        if PASSWORD_FOCUS.swap(is_password, Ordering::SeqCst) != is_password {
            PostMessageW(target as HWND, message, is_password as usize, 0);
        }
    }
}
