//! Windows shell around the pet: a click-through layered window, Raw Input
//! for keystroke *events* (never characters), tray icon and context menu.
//!
//! Two windows share one window procedure:
//! * the visible **pet window** (`WS_EX_LAYERED | TOPMOST | NOACTIVATE`) that
//!   draws the animal, accepts dragging and clicks;
//! * a hidden **control window** that owns Raw Input, timers, the tray icon and
//!   the menu, because menus need a window that is allowed to be foreground.
//!
//! All state lives on the UI thread, so there are no locks and no extra threads.

mod privacy;
mod render;

use std::cell::RefCell;
use std::ffi::c_void;
use std::mem::{size_of, zeroed};
use std::path::PathBuf;
use std::ptr::{null, null_mut};
use std::time::Instant;

use tiny_skia::Pixmap;
use windows_sys::Win32::Foundation::*;
use windows_sys::Win32::Graphics::Gdi::*;
use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
use windows_sys::Win32::System::Registry::*;
use windows_sys::Win32::System::SystemInformation::GetLocalTime;
use windows_sys::Win32::System::Threading::CreateMutexW;
use windows_sys::Win32::UI::HiDpi::*;
use windows_sys::Win32::UI::Input::KeyboardAndMouse::{
    GetKeyState, ReleaseCapture, SetCapture, VK_CAPITAL,
};
use windows_sys::Win32::UI::Input::*;
use windows_sys::Win32::UI::Shell::*;
use windows_sys::Win32::UI::WindowsAndMessaging::*;

use crate::art::{self, ArtOptions};
use crate::config::Config;
use crate::i18n;
use crate::pet::*;
use crate::stats::{Day, Stats};
use render::{wide, Renderer};

const PET_CLASS: &str = "CapyCatPetWindow";
const CTL_CLASS: &str = "CapyCatControlWindow";
const MUTEX_NAME: &str = "Local\\CapyCat.SingleInstance";

const WM_TRAY: u32 = WM_APP + 1;
const WM_POKE: u32 = WM_APP + 2;
const WM_PRIVACY: u32 = WM_APP + 3;

const TIMER_FRAME: usize = 1;
const TIMER_SLOW: usize = 2;
const FRAME_FAST_MS: u32 = 16;
const FRAME_IDLE_MS: u32 = 80;
const FRAME_HIDDEN_MS: u32 = 500;

/// Pets take ids `ID_PET..ID_PET + Species::ALL.len()`.
const ID_PET: usize = 1001;
const ID_SIZE_S: usize = 1010;
const ID_SIZE_M: usize = 1011;
const ID_SIZE_L: usize = 1012;
const ID_BUBBLES: usize = 1020;
const ID_TANGERINE: usize = 1021;
const ID_AUTOSTART: usize = 1022;
const ID_PAUSE: usize = 1023;
const ID_TOGGLE: usize = 1024;
const ID_GUARD: usize = 1025;
const ID_STATS: usize = 1031;
const ID_ABOUT: usize = 1030;
const ID_QUIT: usize = 1099;

struct Drag {
    start_cursor: POINT,
    origin: POINT,
    moved: bool,
}

struct App {
    pet_hwnd: HWND,
    ctl_hwnd: HWND,
    cfg: Config,
    pet: Pet,
    renderer: Renderer,
    dpi: u32,
    last_tick: Instant,
    fast: bool,
    pressed: [bool; 256],
    drag: Option<Drag>,
    paused: bool,
    user_visible: bool,
    fullscreen_hidden: bool,
    tray_icon: HICON,
    tray_keys: u64,
    taskbar_created: u32,
    epoch: Instant,
    stats_saved_keys: u64,
    stats_saved_at: Instant,
}

thread_local! {
    static APP: RefCell<Option<App>> = const { RefCell::new(None) };
}

/// Runs `f` on the app state unless it is already borrowed (for instance while
/// the popup menu runs its own message loop); in that case the message falls
/// through to `DefWindowProcW`.
fn with_app<R>(f: impl FnOnce(&mut App) -> R) -> Option<R> {
    APP.with(|cell| match cell.try_borrow_mut() {
        Ok(mut guard) => guard.as_mut().map(f),
        Err(_) => None,
    })
}

// ---------------------------------------------------------------------------
// Entry point
// ---------------------------------------------------------------------------

pub fn run() {
    unsafe {
        let mutex_name = wide(MUTEX_NAME);
        let mutex = CreateMutexW(null(), 0, mutex_name.as_ptr());
        if !mutex.is_null() && GetLastError() == ERROR_ALREADY_EXISTS {
            // A second launch just pokes the running pet.
            let cls = wide(PET_CLASS);
            let existing = FindWindowW(cls.as_ptr(), null());
            if !existing.is_null() {
                PostMessageW(existing, WM_POKE, 0, 0);
            }
            return;
        }

        SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
        let hinst = GetModuleHandleW(null());

        let pet_class = wide(PET_CLASS);
        let ctl_class = wide(CTL_CLASS);
        for name in [&pet_class, &ctl_class] {
            let wc = WNDCLASSEXW {
                cbSize: size_of::<WNDCLASSEXW>() as u32,
                style: 0,
                lpfnWndProc: Some(wndproc),
                cbClsExtra: 0,
                cbWndExtra: 0,
                hInstance: hinst,
                hIcon: null_mut(),
                hCursor: LoadCursorW(null_mut(), IDC_HAND),
                hbrBackground: null_mut(),
                lpszMenuName: null(),
                lpszClassName: name.as_ptr(),
                hIconSm: null_mut(),
            };
            RegisterClassExW(&wc);
        }

        let cfg = load_config();
        let title = wide(i18n::APP_NAME);

        let ctl_hwnd = CreateWindowExW(
            WS_EX_TOOLWINDOW,
            ctl_class.as_ptr(),
            title.as_ptr(),
            WS_POPUP,
            0,
            0,
            0,
            0,
            null_mut(),
            null_mut(),
            hinst,
            null(),
        );
        let pet_hwnd = CreateWindowExW(
            WS_EX_LAYERED | WS_EX_TOPMOST | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE,
            pet_class.as_ptr(),
            title.as_ptr(),
            WS_POPUP,
            0,
            0,
            16,
            16,
            null_mut(),
            null_mut(),
            hinst,
            null(),
        );
        if ctl_hwnd.is_null() || pet_hwnd.is_null() {
            return;
        }

        let dpi = GetDpiForWindow(pet_hwnd).max(96);
        let Some(renderer) = Renderer::new(cfg.scale() * dpi as f32 / 96.0) else {
            return;
        };

        let seed = (std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.subsec_nanos())
            .unwrap_or(12345))
            ^ 0x9E37_79B9;
        let mut pet = Pet::new(cfg.species, seed);
        // Also drops the greeting bubble when bubbles are switched off.
        pet.set_bubbles_enabled(cfg.bubbles);
        let stats = load_stats();
        let stats_saved_keys = stats.total_keys;
        pet.set_stats(stats);
        pet.set_day(today());
        pet.set_caps(GetKeyState(VK_CAPITAL as i32) & 1 != 0);
        let epoch = Instant::now();
        privacy::ENABLED.store(cfg.password_guard, std::sync::atomic::Ordering::Relaxed);
        privacy::start(ctl_hwnd, WM_PRIVACY, epoch);

        let (x, y) = initial_position(&cfg, renderer.width, renderer.height);
        SetWindowPos(
            pet_hwnd,
            HWND_TOPMOST,
            x,
            y,
            renderer.width,
            renderer.height,
            SWP_NOACTIVATE,
        );

        let taskbar_created = RegisterWindowMessageW(wide("TaskbarCreated").as_ptr());
        let tray_icon = make_icon(cfg.species, cfg.tangerine);

        let app = App {
            pet_hwnd,
            ctl_hwnd,
            cfg,
            pet,
            renderer,
            dpi,
            last_tick: Instant::now(),
            fast: true,
            pressed: [false; 256],
            drag: None,
            paused: false,
            user_visible: true,
            fullscreen_hidden: false,
            tray_icon,
            tray_keys: 0,
            taskbar_created,
            epoch,
            stats_saved_keys,
            stats_saved_at: Instant::now(),
        };
        APP.with(|cell| *cell.borrow_mut() = Some(app));

        with_app(|app| {
            app.set_listening(true);
            app.tray_add();
            app.render();
            ShowWindow(app.pet_hwnd, SW_SHOWNOACTIVATE);
            app.render();
            SetTimer(app.ctl_hwnd, TIMER_FRAME, FRAME_FAST_MS, None);
            SetTimer(app.ctl_hwnd, TIMER_SLOW, 2000, None);
        });

        let mut msg: MSG = zeroed();
        while GetMessageW(&mut msg, null_mut(), 0, 0) > 0 {
            TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }
        APP.with(|cell| *cell.borrow_mut() = None);
    }
}

// ---------------------------------------------------------------------------
// Window procedure
// ---------------------------------------------------------------------------

unsafe extern "system" fn wndproc(hwnd: HWND, msg: u32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    match msg {
        WM_DESTROY => {
            if with_app(|a| a.ctl_hwnd == hwnd).unwrap_or(true) {
                PostQuitMessage(0);
            }
            return 0;
        }
        WM_MOUSEACTIVATE => return MA_NOACTIVATE as LRESULT,
        WM_CLOSE => {
            with_app(|a| a.shutdown());
            if let Some((pet, ctl)) = with_app(|a| (a.pet_hwnd, a.ctl_hwnd)) {
                DestroyWindow(pet);
                DestroyWindow(ctl);
            } else {
                DestroyWindow(hwnd);
            }
            return 0;
        }
        _ => {}
    }

    let handled = with_app(|app| app.handle(hwnd, msg, wparam, lparam)).flatten();
    match handled {
        Some(result) => result,
        None => DefWindowProcW(hwnd, msg, wparam, lparam),
    }
}

impl App {
    /// Returns `Some(result)` when the message was handled.
    unsafe fn handle(
        &mut self,
        hwnd: HWND,
        msg: u32,
        wparam: WPARAM,
        lparam: LPARAM,
    ) -> Option<LRESULT> {
        match msg {
            WM_INPUT if hwnd == self.ctl_hwnd => {
                self.on_raw_input(lparam);
                // Raw input must still reach DefWindowProc for cleanup.
                None
            }
            WM_TIMER if hwnd == self.ctl_hwnd => {
                match wparam {
                    TIMER_FRAME => self.on_frame(),
                    TIMER_SLOW => self.on_slow_tick(),
                    _ => {}
                }
                Some(0)
            }
            WM_TRAY if hwnd == self.ctl_hwnd => {
                match (lparam & 0xFFFF) as u32 {
                    WM_RBUTTONUP | WM_CONTEXTMENU => self.show_menu(),
                    WM_LBUTTONUP | WM_LBUTTONDBLCLK => self.toggle_visible(),
                    _ => {}
                }
                Some(0)
            }
            WM_PRIVACY if hwnd == self.ctl_hwnd => {
                self.pet.set_privacy(wparam != 0);
                self.wake_fast();
                Some(0)
            }
            WM_POKE if hwnd == self.pet_hwnd => {
                self.pet.click();
                self.wake_fast();
                Some(0)
            }
            WM_LBUTTONDOWN if hwnd == self.pet_hwnd => {
                let mut cursor = POINT { x: 0, y: 0 };
                GetCursorPos(&mut cursor);
                let mut rect: RECT = zeroed();
                GetWindowRect(self.pet_hwnd, &mut rect);
                self.drag = Some(Drag {
                    start_cursor: cursor,
                    origin: POINT {
                        x: rect.left,
                        y: rect.top,
                    },
                    moved: false,
                });
                SetCapture(self.pet_hwnd);
                Some(0)
            }
            WM_MOUSEMOVE if hwnd == self.pet_hwnd => {
                if let Some(drag) = self.drag.as_mut() {
                    let mut cursor = POINT { x: 0, y: 0 };
                    GetCursorPos(&mut cursor);
                    let dx = cursor.x - drag.start_cursor.x;
                    let dy = cursor.y - drag.start_cursor.y;
                    if dx.abs() + dy.abs() > 4 {
                        drag.moved = true;
                    }
                    if drag.moved {
                        SetWindowPos(
                            self.pet_hwnd,
                            null_mut(),
                            drag.origin.x + dx,
                            drag.origin.y + dy,
                            0,
                            0,
                            SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE,
                        );
                    }
                }
                Some(0)
            }
            WM_LBUTTONUP if hwnd == self.pet_hwnd => {
                if let Some(drag) = self.drag.take() {
                    ReleaseCapture();
                    if drag.moved {
                        self.remember_position();
                    } else {
                        self.pet.click();
                        self.wake_fast();
                    }
                }
                Some(0)
            }
            WM_RBUTTONUP if hwnd == self.pet_hwnd => {
                self.show_menu();
                Some(0)
            }
            WM_DPICHANGED if hwnd == self.pet_hwnd => {
                self.dpi = (wparam & 0xFFFF) as u32;
                self.apply_scale();
                Some(0)
            }
            WM_DISPLAYCHANGE => {
                self.ensure_on_screen();
                Some(0)
            }
            WM_ENDSESSION => {
                if wparam != 0 {
                    self.save_config();
                    self.save_stats();
                }
                Some(0)
            }
            _ if msg == self.taskbar_created && msg != 0 => {
                self.tray_add();
                Some(0)
            }
            _ => None,
        }
    }

    // -- input ---------------------------------------------------------------

    unsafe fn on_raw_input(&mut self, lparam: LPARAM) {
        let header_size = size_of::<RAWINPUTHEADER>() as u32;
        let mut size = 0u32;
        GetRawInputData(
            lparam as HRAWINPUT,
            RID_INPUT,
            null_mut(),
            &mut size,
            header_size,
        );
        if size == 0 || size > 512 {
            return;
        }
        let mut buf = [0u64; 64];
        let got = GetRawInputData(
            lparam as HRAWINPUT,
            RID_INPUT,
            buf.as_mut_ptr() as *mut c_void,
            &mut size,
            header_size,
        );
        if got != size {
            return;
        }
        let ri = &*(buf.as_ptr() as *const RAWINPUT);
        if ri.header.dwType != RIM_TYPEKEYBOARD {
            return;
        }
        let kb = ri.data.keyboard;
        let vk = kb.VKey as usize;
        if vk == 0 || vk >= 255 {
            return;
        }
        if kb.Flags as u32 & RI_KEY_BREAK != 0 {
            self.pressed[vk] = false;
        } else if !self.pressed[vk] {
            // Auto-repeat is ignored: only fresh presses move the paws.
            self.pressed[vk] = true;
            let now_ms = self.epoch.elapsed().as_millis() as u64;
            privacy::LAST_KEY_MS.store(now_ms, std::sync::atomic::Ordering::Relaxed);
            // Inside a password field keys are dropped right here.
            if privacy::PASSWORD_FOCUS.load(std::sync::atomic::Ordering::SeqCst) {
                return;
            }
            if !self.paused {
                let ctrl = self.pressed[0x11] || self.pressed[0xA2] || self.pressed[0xA3];
                self.pet.key_down(vk as u32, ctrl);
                self.wake_fast();
            }
        }
    }

    fn update_guard(&self) {
        let on = self.cfg.password_guard && !self.paused;
        privacy::ENABLED.store(on, std::sync::atomic::Ordering::Relaxed);
    }

    unsafe fn set_listening(&mut self, on: bool) {
        let dev = if on {
            RAWINPUTDEVICE {
                usUsagePage: 0x01,
                usUsage: 0x06,
                dwFlags: RIDEV_INPUTSINK,
                hwndTarget: self.ctl_hwnd,
            }
        } else {
            RAWINPUTDEVICE {
                usUsagePage: 0x01,
                usUsage: 0x06,
                dwFlags: RIDEV_REMOVE,
                hwndTarget: null_mut(),
            }
        };
        RegisterRawInputDevices(&dev, 1, size_of::<RAWINPUTDEVICE>() as u32);
        self.pressed = [false; 256];
    }

    // -- timers and drawing --------------------------------------------------

    unsafe fn visible(&self) -> bool {
        self.user_visible && !self.fullscreen_hidden
    }

    unsafe fn set_frame_interval(&mut self, ms: u32, fast: bool) {
        self.fast = fast;
        SetTimer(self.ctl_hwnd, TIMER_FRAME, ms, None);
    }

    unsafe fn wake_fast(&mut self) {
        if !self.fast && self.visible() {
            self.set_frame_interval(FRAME_FAST_MS, true);
        }
    }

    fn device_scale(&self) -> f32 {
        self.cfg.scale() * self.dpi as f32 / 96.0
    }

    unsafe fn render(&mut self) {
        let opts = ArtOptions {
            tangerine: self.cfg.tangerine,
        };
        let pose = self.pet.pose();
        let speed = (pose.speed > 0).then(|| i18n::speed_label(pose.speed));
        self.renderer.present(
            self.pet_hwnd,
            self.pet.species(),
            pose,
            opts,
            self.pet.bubble(),
            speed.as_deref(),
        );
    }

    unsafe fn on_frame(&mut self) {
        let now = Instant::now();
        let dt = now.duration_since(self.last_tick).as_secs_f32();
        self.last_tick = now;
        if !self.visible() {
            if self.fast {
                self.set_frame_interval(FRAME_HIDDEN_MS, false);
            }
            return;
        }

        let mut cursor = POINT { x: 0, y: 0 };
        let mut rect: RECT = zeroed();
        let look = if GetCursorPos(&mut cursor) != 0 && GetWindowRect(self.pet_hwnd, &mut rect) != 0
        {
            let s = self.device_scale();
            let hx = rect.left as f32 + HEAD_CX * s;
            let hy = rect.top as f32 + HEAD_CY * s;
            Some(((cursor.x as f32 - hx) / s, (cursor.y as f32 - hy) / s))
        } else {
            None
        };

        let changed = self.pet.update(dt, look);
        if changed {
            self.render();
        }
        let busy = self.pet.is_busy();
        if busy != self.fast {
            self.set_frame_interval(if busy { FRAME_FAST_MS } else { FRAME_IDLE_MS }, busy);
        }
    }

    unsafe fn on_slow_tick(&mut self) {
        // Hide while a full-screen game, video or presentation runs.
        let mut state: i32 = 0;
        let hr = SHQueryUserNotificationState(&mut state);
        let fullscreen = hr >= 0 && (2..=4).contains(&state);
        if fullscreen != self.fullscreen_hidden {
            self.fullscreen_hidden = fullscreen;
            self.apply_visibility();
        }
        if self.visible() {
            // Some apps push themselves above us; take the top spot back.
            SetWindowPos(
                self.pet_hwnd,
                HWND_TOPMOST,
                0,
                0,
                0,
                0,
                SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE,
            );
        }
        self.pet.set_day(today());
        let keys = self.pet.stats().today_keys;
        if keys / 25 != self.tray_keys / 25 || keys < self.tray_keys {
            self.tray_keys = keys;
            self.tray_update_tip();
        }
        // Save counters at most every 30 seconds, and only if they changed.
        let total = self.pet.stats().total_keys;
        if total != self.stats_saved_keys && self.stats_saved_at.elapsed().as_secs() >= 30 {
            self.save_stats();
        }
    }

    unsafe fn apply_visibility(&mut self) {
        if self.visible() {
            ShowWindow(self.pet_hwnd, SW_SHOWNOACTIVATE);
            self.last_tick = Instant::now();
            self.render();
            self.set_frame_interval(FRAME_FAST_MS, true);
        } else {
            ShowWindow(self.pet_hwnd, SW_HIDE);
            self.set_frame_interval(FRAME_HIDDEN_MS, false);
        }
    }

    unsafe fn toggle_visible(&mut self) {
        self.user_visible = !self.user_visible;
        self.apply_visibility();
    }

    // -- geometry ------------------------------------------------------------

    unsafe fn apply_scale(&mut self) {
        let mut rect: RECT = zeroed();
        GetWindowRect(self.pet_hwnd, &mut rect);
        let Some(new) = Renderer::new(self.device_scale()) else {
            return;
        };
        let old_w = rect.right - rect.left;
        let old_h = rect.bottom - rect.top;
        // Keep the pet standing on the same spot.
        let x = rect.left + (old_w - new.width) / 2;
        let y = rect.top + (old_h - new.height);
        self.renderer = new;
        SetWindowPos(
            self.pet_hwnd,
            null_mut(),
            x,
            y,
            self.renderer.width,
            self.renderer.height,
            SWP_NOZORDER | SWP_NOACTIVATE,
        );
        self.ensure_on_screen();
        self.render();
        self.remember_position();
    }

    unsafe fn ensure_on_screen(&mut self) {
        let mut rect: RECT = zeroed();
        GetWindowRect(self.pet_hwnd, &mut rect);
        let cx = (rect.left + rect.right) / 2;
        let cy = (rect.top + rect.bottom) / 2;
        if !point_on_screen(cx, cy) {
            let (x, y) = default_position(self.renderer.width, self.renderer.height);
            SetWindowPos(
                self.pet_hwnd,
                null_mut(),
                x,
                y,
                0,
                0,
                SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE,
            );
        }
    }

    unsafe fn remember_position(&mut self) {
        let mut rect: RECT = zeroed();
        if GetWindowRect(self.pet_hwnd, &mut rect) != 0 {
            self.cfg.x = Some(rect.left);
            self.cfg.y = Some(rect.top);
            self.save_config();
        }
    }

    fn save_config(&self) {
        if let Some(path) = config_path() {
            if let Some(dir) = path.parent() {
                let _ = std::fs::create_dir_all(dir);
            }
            let _ = std::fs::write(path, self.cfg.serialize());
        }
    }

    fn save_stats(&mut self) {
        if let Some(path) = data_path("stats.ini") {
            let _ = std::fs::write(path, self.pet.stats().serialize());
        }
        self.stats_saved_keys = self.pet.stats().total_keys;
        self.stats_saved_at = Instant::now();
    }

    unsafe fn shutdown(&mut self) {
        self.save_config();
        self.save_stats();
        self.tray_remove();
        if !self.tray_icon.is_null() {
            DestroyIcon(self.tray_icon);
            self.tray_icon = null_mut();
        }
    }

    // -- tray and menu -------------------------------------------------------

    unsafe fn tray_data(&self, flags: u32) -> NOTIFYICONDATAW {
        let mut nid: NOTIFYICONDATAW = zeroed();
        nid.cbSize = size_of::<NOTIFYICONDATAW>() as u32;
        nid.hWnd = self.ctl_hwnd;
        nid.uID = 1;
        nid.uFlags = flags;
        nid.uCallbackMessage = WM_TRAY;
        nid.hIcon = self.tray_icon;
        let tip = i18n::tooltip(self.pet.stats().today_keys, self.paused);
        for (dst, src) in nid.szTip.iter_mut().zip(tip.encode_utf16().take(127)) {
            *dst = src;
        }
        nid
    }

    unsafe fn tray_add(&mut self) {
        let nid = self.tray_data(NIF_ICON | NIF_MESSAGE | NIF_TIP);
        Shell_NotifyIconW(NIM_ADD, &nid);
    }

    unsafe fn tray_update_tip(&mut self) {
        let nid = self.tray_data(NIF_TIP);
        Shell_NotifyIconW(NIM_MODIFY, &nid);
    }

    unsafe fn tray_update_icon(&mut self) {
        if !self.tray_icon.is_null() {
            DestroyIcon(self.tray_icon);
        }
        self.tray_icon = make_icon(self.cfg.species, self.cfg.tangerine);
        let nid = self.tray_data(NIF_ICON | NIF_TIP);
        Shell_NotifyIconW(NIM_MODIFY, &nid);
    }

    unsafe fn tray_remove(&mut self) {
        let nid = self.tray_data(0);
        Shell_NotifyIconW(NIM_DELETE, &nid);
    }

    unsafe fn show_menu(&mut self) {
        let menu = CreatePopupMenu();
        let sizes = CreatePopupMenu();
        let flag = |on: bool| MF_STRING | if on { MF_CHECKED } else { MF_UNCHECKED };
        let add = |m: HMENU, flags: u32, id: usize, text: &str| {
            let w = wide(text);
            AppendMenuW(m, flags, id, w.as_ptr());
        };

        let pets = CreatePopupMenu();
        for (i, species) in Species::ALL.into_iter().enumerate() {
            add(
                pets,
                flag(self.cfg.species == species),
                ID_PET + i,
                i18n::pet_name(species),
            );
        }
        let pets_title = wide(&format!(
            "{}: {}",
            i18n::MENU_PET,
            i18n::pet_name(self.cfg.species)
        ));
        AppendMenuW(
            menu,
            MF_POPUP | MF_STRING,
            pets as usize,
            pets_title.as_ptr(),
        );
        AppendMenuW(menu, MF_SEPARATOR, 0, null());

        add(
            sizes,
            flag(self.cfg.scale_pct == 75),
            ID_SIZE_S,
            i18n::MENU_SIZE_SMALL,
        );
        add(
            sizes,
            flag(self.cfg.scale_pct == 100),
            ID_SIZE_M,
            i18n::MENU_SIZE_MEDIUM,
        );
        add(
            sizes,
            flag(self.cfg.scale_pct == 150),
            ID_SIZE_L,
            i18n::MENU_SIZE_LARGE,
        );
        let size_title = wide(i18n::MENU_SIZE);
        AppendMenuW(
            menu,
            MF_POPUP | MF_STRING,
            sizes as usize,
            size_title.as_ptr(),
        );

        add(menu, flag(self.cfg.bubbles), ID_BUBBLES, i18n::MENU_BUBBLES);
        add(
            menu,
            flag(self.cfg.tangerine),
            ID_TANGERINE,
            i18n::MENU_ACCESSORY,
        );
        add(
            menu,
            flag(autostart_enabled()),
            ID_AUTOSTART,
            i18n::MENU_AUTOSTART,
        );
        add(
            menu,
            flag(self.cfg.password_guard),
            ID_GUARD,
            i18n::MENU_GUARD,
        );
        add(menu, flag(self.paused), ID_PAUSE, i18n::MENU_PAUSE);
        AppendMenuW(menu, MF_SEPARATOR, 0, null());
        let toggle = if self.user_visible {
            i18n::MENU_HIDE
        } else {
            i18n::MENU_SHOW
        };
        add(menu, MF_STRING, ID_TOGGLE, toggle);
        add(menu, MF_STRING, ID_STATS, i18n::MENU_STATS);
        add(menu, MF_STRING, ID_ABOUT, i18n::MENU_ABOUT);
        AppendMenuW(menu, MF_SEPARATOR, 0, null());
        add(menu, MF_STRING, ID_QUIT, i18n::MENU_QUIT);

        let mut pt = POINT { x: 0, y: 0 };
        GetCursorPos(&mut pt);
        SetForegroundWindow(self.ctl_hwnd);
        let cmd = TrackPopupMenu(
            menu,
            TPM_RETURNCMD | TPM_NONOTIFY | TPM_RIGHTBUTTON | TPM_BOTTOMALIGN,
            pt.x,
            pt.y,
            0,
            self.ctl_hwnd,
            null(),
        );
        PostMessageW(self.ctl_hwnd, WM_NULL, 0, 0);
        DestroyMenu(menu); // also destroys the submenus
        if cmd > 0 {
            self.command(cmd as usize);
        }
    }

    unsafe fn command(&mut self, id: usize) {
        match id {
            _ if (ID_PET..ID_PET + Species::ALL.len()).contains(&id) => {
                self.cfg.species = Species::ALL[id - ID_PET];
                self.pet.set_species(self.cfg.species);
                self.tray_update_icon();
                self.save_config();
            }
            ID_SIZE_S | ID_SIZE_M | ID_SIZE_L => {
                self.cfg.scale_pct = match id {
                    ID_SIZE_S => 75,
                    ID_SIZE_M => 100,
                    _ => 150,
                };
                self.save_config();
                self.apply_scale();
            }
            ID_BUBBLES => {
                self.cfg.bubbles = !self.cfg.bubbles;
                self.pet.set_bubbles_enabled(self.cfg.bubbles);
                self.save_config();
            }
            ID_TANGERINE => {
                self.cfg.tangerine = !self.cfg.tangerine;
                self.tray_update_icon();
                self.save_config();
            }
            ID_AUTOSTART => set_autostart(!autostart_enabled()),
            ID_GUARD => {
                self.cfg.password_guard = !self.cfg.password_guard;
                self.update_guard();
                if !self.cfg.password_guard {
                    self.pet.set_privacy(false);
                }
                self.save_config();
            }
            ID_STATS => {
                let text = wide(&i18n::stats_text(self.pet.stats()));
                let title = wide(i18n::STATS_TITLE);
                MessageBoxW(
                    self.ctl_hwnd,
                    text.as_ptr(),
                    title.as_ptr(),
                    MB_OK | MB_ICONINFORMATION | MB_TOPMOST,
                );
                return;
            }
            ID_PAUSE => {
                self.paused = !self.paused;
                self.update_guard();
                self.set_listening(!self.paused);
                self.pet.set_paused(self.paused);
                self.tray_update_tip();
            }
            ID_TOGGLE => {
                self.toggle_visible();
                return;
            }
            ID_ABOUT => {
                let text = wide(&i18n::about_text());
                let title = wide(i18n::ABOUT_TITLE);
                let answer = MessageBoxW(
                    self.ctl_hwnd,
                    text.as_ptr(),
                    title.as_ptr(),
                    MB_YESNO | MB_ICONINFORMATION | MB_TOPMOST,
                );
                if answer == IDYES {
                    let verb = wide("open");
                    let url = wide(i18n::REPO_URL);
                    ShellExecuteW(
                        null_mut(),
                        verb.as_ptr(),
                        url.as_ptr(),
                        null(),
                        null(),
                        SW_SHOWNORMAL,
                    );
                }
                return;
            }
            ID_QUIT => {
                PostMessageW(self.ctl_hwnd, WM_CLOSE, 0, 0);
                return;
            }
            _ => return,
        }
        self.wake_fast();
        self.render();
    }
}

// ---------------------------------------------------------------------------
// Helpers
// ---------------------------------------------------------------------------

fn data_path(file: &str) -> Option<PathBuf> {
    let base = std::env::var_os("APPDATA")?;
    let dir = PathBuf::from(base).join("CapyCat");
    let _ = std::fs::create_dir_all(&dir);
    Some(dir.join(file))
}

fn config_path() -> Option<PathBuf> {
    data_path("config.ini")
}

fn load_stats() -> Stats {
    data_path("stats.ini")
        .and_then(|p| std::fs::read_to_string(p).ok())
        .map(|t| Stats::parse(&t))
        .unwrap_or_default()
}

/// Today's local date as `yyyymmdd`.
fn today() -> Day {
    unsafe {
        let mut st = zeroed();
        GetLocalTime(&mut st);
        let st: windows_sys::Win32::Foundation::SYSTEMTIME = st;
        st.wYear as u32 * 10000 + st.wMonth as u32 * 100 + st.wDay as u32
    }
}

fn load_config() -> Config {
    config_path()
        .and_then(|p| std::fs::read_to_string(p).ok())
        .map(|t| Config::parse(&t))
        .unwrap_or_default()
}

unsafe fn point_on_screen(x: i32, y: i32) -> bool {
    let vx = GetSystemMetrics(SM_XVIRTUALSCREEN);
    let vy = GetSystemMetrics(SM_YVIRTUALSCREEN);
    let vw = GetSystemMetrics(SM_CXVIRTUALSCREEN);
    let vh = GetSystemMetrics(SM_CYVIRTUALSCREEN);
    x >= vx && x < vx + vw && y >= vy && y < vy + vh
}

unsafe fn default_position(w: i32, h: i32) -> (i32, i32) {
    let mut work: RECT = zeroed();
    SystemParametersInfoW(SPI_GETWORKAREA, 0, &mut work as *mut RECT as *mut c_void, 0);
    (work.right - w - 24, work.bottom - h - 4)
}

unsafe fn initial_position(cfg: &Config, w: i32, h: i32) -> (i32, i32) {
    if let (Some(x), Some(y)) = (cfg.x, cfg.y) {
        if point_on_screen(x + w / 2, y + h / 2) {
            return (x, y);
        }
    }
    default_position(w, h)
}

/// Builds a tray icon from the same vector art as the window.
unsafe fn make_icon(species: Species, tangerine: bool) -> HICON {
    let size = GetSystemMetrics(SM_CXSMICON).clamp(16, 64) as u32;
    let Some(mut pm) = Pixmap::new(size, size) else {
        return null_mut();
    };
    art::draw_icon(&mut pm.as_mut(), size, species, ArtOptions { tangerine });

    let mut bmi: BITMAPINFO = zeroed();
    bmi.bmiHeader.biSize = size_of::<BITMAPINFOHEADER>() as u32;
    bmi.bmiHeader.biWidth = size as i32;
    bmi.bmiHeader.biHeight = -(size as i32);
    bmi.bmiHeader.biPlanes = 1;
    bmi.bmiHeader.biBitCount = 32;
    bmi.bmiHeader.biCompression = BI_RGB;
    let mut bits: *mut c_void = null_mut();
    let screen = GetDC(null_mut());
    let color = CreateDIBSection(screen, &bmi, DIB_RGB_COLORS, &mut bits, null_mut(), 0);
    ReleaseDC(null_mut(), screen);
    if color.is_null() || bits.is_null() {
        return null_mut();
    }
    let dst = std::slice::from_raw_parts_mut(bits as *mut u8, (size * size * 4) as usize);
    for (d, p) in dst.chunks_exact_mut(4).zip(pm.data().chunks_exact(4)) {
        d[0] = p[2];
        d[1] = p[1];
        d[2] = p[0];
        d[3] = p[3];
    }
    let mask_bits = vec![0u8; (size.div_ceil(16) * 2 * size) as usize];
    let mask = CreateBitmap(
        size as i32,
        size as i32,
        1,
        1,
        mask_bits.as_ptr() as *const c_void,
    );
    let info = ICONINFO {
        fIcon: 1,
        xHotspot: 0,
        yHotspot: 0,
        hbmMask: mask,
        hbmColor: color,
    };
    let icon = CreateIconIndirect(&info);
    DeleteObject(color);
    DeleteObject(mask);
    icon
}

const RUN_KEY: &str = "Software\\Microsoft\\Windows\\CurrentVersion\\Run";
const RUN_VALUE: &str = "CapyCat";

fn autostart_enabled() -> bool {
    unsafe {
        let key = wide(RUN_KEY);
        let value = wide(RUN_VALUE);
        let mut hkey: HKEY = null_mut();
        if RegOpenKeyExW(HKEY_CURRENT_USER, key.as_ptr(), 0, KEY_READ, &mut hkey) != 0 {
            return false;
        }
        let found = RegQueryValueExW(
            hkey,
            value.as_ptr(),
            null(),
            null_mut(),
            null_mut(),
            null_mut(),
        ) == 0;
        RegCloseKey(hkey);
        found
    }
}

fn set_autostart(on: bool) {
    unsafe {
        let key = wide(RUN_KEY);
        let value = wide(RUN_VALUE);
        let mut hkey: HKEY = null_mut();
        if RegOpenKeyExW(HKEY_CURRENT_USER, key.as_ptr(), 0, KEY_SET_VALUE, &mut hkey) != 0 {
            return;
        }
        if on {
            if let Ok(exe) = std::env::current_exe() {
                let cmd = wide(&format!("\"{}\"", exe.display()));
                RegSetValueExW(
                    hkey,
                    value.as_ptr(),
                    0,
                    REG_SZ,
                    cmd.as_ptr() as *const u8,
                    (cmd.len() * 2) as u32,
                );
            }
        } else {
            RegDeleteValueW(hkey, value.as_ptr());
        }
        RegCloseKey(hkey);
    }
}
