//! Password field guard. A background thread asks Windows which control has
//! keyboard focus and whether it is a password field (UI Automation
//! `IsPassword`, plus the classic `ES_PASSWORD` edit style). While it is, the
//! UI thread drops every key event and the pet covers its eyes.
//!
//! The thread never reads text, values or names of controls: only the
//! password flag. To stay light it asks UI Automation only when focus moved to
//! another window or while the user is typing.

use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::time::{Duration, Instant};

use windows::Win32::System::Com::{
    CoCreateInstance, CoInitializeEx, CLSCTX_INPROC_SERVER, COINIT_MULTITHREADED,
};
use windows::Win32::UI::Accessibility::{CUIAutomation, IUIAutomation};
use windows_sys::Win32::Foundation::HWND;
use windows_sys::Win32::UI::WindowsAndMessaging::{
    GetClassNameW, GetGUIThreadInfo, GetWindowLongW, PostMessageW, GUITHREADINFO, GWL_STYLE,
};

/// True while a password field has focus.
pub static PASSWORD_FOCUS: AtomicBool = AtomicBool::new(false);
/// The guard runs only when enabled in the menu and the pet is listening.
pub static ENABLED: AtomicBool = AtomicBool::new(true);
/// Milliseconds since start of the last key press, written by the UI thread.
pub static LAST_KEY_MS: AtomicU64 = AtomicU64::new(0);

const ES_PASSWORD: i32 = 0x20;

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
    let mut last_focus: usize = 0;
    let mut last_uia = Instant::now() - Duration::from_secs(10);
    let mut uia_answer = false;

    loop {
        std::thread::sleep(Duration::from_millis(120));
        let enabled = ENABLED.load(Ordering::Relaxed);

        let mut info: GUITHREADINFO = std::mem::zeroed();
        info.cbSize = std::mem::size_of::<GUITHREADINFO>() as u32;
        let focus = if GetGUIThreadInfo(0, &mut info) != 0 {
            info.hwndFocus
        } else {
            std::ptr::null_mut()
        };

        let mut is_password = false;
        if enabled {
            is_password = classic_password_edit(focus);
            if !is_password {
                if let Some(uia) = uia.as_ref() {
                    let now_ms = epoch.elapsed().as_millis() as u64;
                    let typing = now_ms.saturating_sub(LAST_KEY_MS.load(Ordering::Relaxed)) < 3000;
                    let focus_moved = focus as usize != last_focus;
                    if focus_moved || (typing && last_uia.elapsed() >= Duration::from_millis(240)) {
                        last_uia = Instant::now();
                        uia_answer = uia
                            .GetFocusedElement()
                            .and_then(|el| el.CurrentIsPassword())
                            .map(|b| b.as_bool())
                            .unwrap_or(false);
                    }
                    is_password = uia_answer;
                }
            }
        } else {
            uia_answer = false;
        }
        last_focus = focus as usize;

        if PASSWORD_FOCUS.swap(is_password, Ordering::SeqCst) != is_password {
            PostMessageW(target as HWND, message, is_password as usize, 0);
        }
    }
}

/// Old-style Win32 edit boxes mark passwords with the `ES_PASSWORD` style.
unsafe fn classic_password_edit(hwnd: HWND) -> bool {
    if hwnd.is_null() {
        return false;
    }
    let mut buf = [0u16; 64];
    let n = GetClassNameW(hwnd, buf.as_mut_ptr(), buf.len() as i32);
    if n <= 0 {
        return false;
    }
    let class = String::from_utf16_lossy(&buf[..n as usize]).to_ascii_lowercase();
    if !class.contains("edit") {
        return false;
    }
    GetWindowLongW(hwnd, GWL_STYLE) & ES_PASSWORD != 0
}
