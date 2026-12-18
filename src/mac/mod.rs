//! macOS shell around the pet: a transparent floating panel, a listen-only
//! Quartz event tap for keystroke *events* (never characters), a menu bar
//! item and the same menu as on Windows.
//!
//! * The **panel** is borderless and non-activating, so clicking the pet never
//!   steals focus from the app you are typing in. It floats above normal
//!   windows on every Space and stays out of full-screen apps.
//! * Frames are drawn by the shared tiny-skia artwork into a pixel buffer that
//!   becomes the contents of a Core Animation layer.
//! * The **event tap** needs the "Input Monitoring" permission. Until it is
//!   granted the pet asks for it in a bubble and keeps retrying quietly.
//! * **Password fields** turn on macOS Secure Input, which hides keystrokes
//!   from every tap anyway; the pet notices it and covers its eyes.
//!
//! All state lives on the main thread: timers, the tap and the menu all run on
//! the main run loop, so there are no locks and no extra threads.

mod render;

use std::cell::RefCell;
use std::ffi::c_void;
use std::path::PathBuf;
use std::ptr::{null_mut, NonNull};
use std::time::Instant;

use block2::RcBlock;
use objc2::rc::{autoreleasepool, Retained};
use objc2::runtime::{AnyObject, NSObject, NSObjectProtocol};
use objc2::{define_class, msg_send, sel, AllocAnyThread, MainThreadMarker, MainThreadOnly};
use objc2_app_kit::{
    NSAlert, NSAlertSecondButtonReturn, NSApplication, NSApplicationActivationPolicy,
    NSBackingStoreType, NSColor, NSControlStateValueOn, NSEvent, NSEventMask, NSEventType,
    NSFloatingWindowLevel, NSImage, NSMenu, NSMenuItem, NSPanel, NSScreen,
    NSSquareStatusItemLength, NSStatusBar, NSStatusItem, NSView, NSWindowCollectionBehavior,
    NSWindowStyleMask, NSWorkspace,
};
use objc2_core_foundation::{kCFRunLoopCommonModes, CFMachPort, CFRetained, CFRunLoop};
use objc2_core_graphics::{
    CGEvent, CGEventField, CGEventFlags, CGEventSource, CGEventSourceStateID, CGEventTapLocation,
    CGEventTapOptions, CGEventTapPlacement, CGEventTapProxy, CGEventType,
    CGPreflightListenEventAccess, CGRequestListenEventAccess,
};
use objc2_foundation::{
    NSCalendar, NSCalendarUnit, NSDate, NSPoint, NSRect, NSSize, NSString, NSTimer, NSURL,
};
use objc2_quartz_core::CALayer;
use tiny_skia::Pixmap;

use crate::art::{self, ArtOptions};
use crate::config::Config;
use crate::i18n;
use crate::keys::{mac_modifier_flag, vk_from_mac};
use crate::pet::*;
use crate::stats::{Day, Stats};
use render::Renderer;

const FRAME_FAST: f64 = 0.016;
const FRAME_IDLE: f64 = 0.080;
const FRAME_HIDDEN: f64 = 0.500;
const SLOW_TICK: f64 = 2.0;

/// macOS virtual key code of Caps Lock.
const KC_CAPS: u16 = 0x39;

/// Pets take tags `ID_PET..ID_PET + Species::ALL.len()`.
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
const ID_PERMISSION: usize = 1026;
const ID_ABOUT: usize = 1030;
const ID_STATS: usize = 1031;
const ID_QUIT: usize = 1099;

const PRIVACY_PANE: &str =
    "x-apple.systempreferences:com.apple.preference.security?Privacy_ListenEvent";

#[link(name = "Carbon", kind = "framework")]
extern "C" {
    /// True while some app (a password field, a terminal's "secure keyboard
    /// entry", a password manager) hides keystrokes from other processes.
    fn IsSecureEventInputEnabled() -> u8;
}

struct Drag {
    start: NSPoint,
    origin: NSPoint,
    moved: bool,
}

struct App {
    mtm: MainThreadMarker,
    panel: Retained<NSPanel>,
    view: Retained<NSView>,
    layer: Retained<CALayer>,
    status: Retained<NSStatusItem>,
    target: Retained<MenuTarget>,
    cfg: Config,
    pet: Pet,
    renderer: Renderer,
    backing: f64,
    last_tick: Instant,
    fast: bool,
    frame_timer: Option<Retained<NSTimer>>,
    tap: Option<CFRetained<CFMachPort>>,
    caps: bool,
    drag: Option<Drag>,
    /// The panel lets clicks through while the cursor is over a transparent
    /// pixel, so only the animal itself is clickable.
    click_through: bool,
    paused: bool,
    user_visible: bool,
    secure_checked: Instant,
    tip_keys: u64,
    stats_saved_keys: u64,
    stats_saved_at: Instant,
}

thread_local! {
    static APP: RefCell<Option<App>> = const { RefCell::new(None) };
}

/// Runs `f` on the app state unless it is already borrowed; nested events
/// are simply dropped in that case.
fn with_app<R>(f: impl FnOnce(&mut App) -> R) -> Option<R> {
    APP.with(|cell| match cell.try_borrow_mut() {
        Ok(mut guard) => guard.as_mut().map(f),
        Err(_) => None,
    })
}

// ---------------------------------------------------------------------------
// Menu target: an Objective-C object whose action forwards the item's tag.
// ---------------------------------------------------------------------------

define_class!(
    #[unsafe(super(NSObject))]
    #[thread_kind = MainThreadOnly]
    #[name = "CapyCatMenuTarget"]
    struct MenuTarget;

    unsafe impl NSObjectProtocol for MenuTarget {}

    impl MenuTarget {
        #[unsafe(method(menuAction:))]
        fn menu_action(&self, sender: &NSMenuItem) {
            run_command(self.mtm(), sender.tag() as usize);
        }
    }
);

impl MenuTarget {
    fn new(mtm: MainThreadMarker) -> Retained<Self> {
        let this = Self::alloc(mtm).set_ivars(());
        // SAFETY: NSObject's designated initialiser.
        unsafe { msg_send![super(this), init] }
    }
}

/// What has to happen after a menu command, outside the state borrow
/// (modal alerts run their own event loop).
enum After {
    Nothing,
    Alert {
        title: &'static str,
        text: String,
        link: bool,
    },
    Quit,
}

fn run_command(mtm: MainThreadMarker, id: usize) {
    match with_app(|app| app.command(id)) {
        Some(After::Alert { title, text, link }) => {
            if show_alert(mtm, title, &text, link) {
                open_url(i18n::REPO_URL);
            }
        }
        Some(After::Quit) => NSApplication::sharedApplication(mtm).terminate(None),
        Some(After::Nothing) | None => {}
    }
}

/// Shows a modal alert; returns true when the second ("GitHub") button was
/// pressed.
fn show_alert(mtm: MainThreadMarker, title: &str, text: &str, link: bool) -> bool {
    let app = NSApplication::sharedApplication(mtm);
    #[allow(deprecated)]
    app.activateIgnoringOtherApps(true);
    let alert = NSAlert::new(mtm);
    alert.setMessageText(&NSString::from_str(title));
    alert.setInformativeText(&NSString::from_str(text));
    alert.addButtonWithTitle(&NSString::from_str(i18n::BUTTON_OK));
    if link {
        alert.addButtonWithTitle(&NSString::from_str(i18n::BUTTON_GITHUB));
    }
    link && alert.runModal() == NSAlertSecondButtonReturn
}

fn open_url(url: &str) {
    if let Some(url) = NSURL::URLWithString(&NSString::from_str(url)) {
        NSWorkspace::sharedWorkspace().openURL(&url);
    }
}

// ---------------------------------------------------------------------------
// Entry point
// ---------------------------------------------------------------------------

pub fn run() {
    let Some(mtm) = MainThreadMarker::new() else {
        return;
    };
    let ns_app = NSApplication::sharedApplication(mtm);
    // No Dock icon and no app menu: the pet lives in the menu bar.
    ns_app.setActivationPolicy(NSApplicationActivationPolicy::Accessory);

    let cfg = load_config();
    let points = cfg.scale() as f64;
    let (w, h) = (CANVAS_W as f64 * points, CANVAS_H as f64 * points);
    let origin = initial_position(mtm, &cfg, w, h);

    let panel = NSPanel::initWithContentRect_styleMask_backing_defer(
        NSPanel::alloc(mtm),
        NSRect::new(origin, NSSize::new(w, h)),
        NSWindowStyleMask::Borderless | NSWindowStyleMask::NonactivatingPanel,
        NSBackingStoreType::Buffered,
        false,
    );
    // SAFETY: we keep our own strong reference to the panel.
    unsafe { panel.setReleasedWhenClosed(false) };
    panel.setOpaque(false);
    panel.setBackgroundColor(Some(&NSColor::clearColor()));
    panel.setHasShadow(false);
    panel.setLevel(NSFloatingWindowLevel);
    panel.setCollectionBehavior(
        NSWindowCollectionBehavior::CanJoinAllSpaces
            | NSWindowCollectionBehavior::Stationary
            | NSWindowCollectionBehavior::IgnoresCycle,
    );
    panel.setHidesOnDeactivate(false);
    panel.setFloatingPanel(true);
    panel.setBecomesKeyOnlyIfNeeded(true);

    let Some(view) = panel.contentView() else {
        return;
    };
    // A layer-hosting view: we own the layer and set its contents directly.
    let layer = CALayer::new();
    view.setLayer(Some(&layer));
    view.setWantsLayer(true);
    layer.setFrame(view.bounds());

    let backing = panel.backingScaleFactor().max(1.0);
    layer.setContentsScale(backing);
    let Some(renderer) = Renderer::new(cfg.scale() * backing as f32) else {
        return;
    };

    let seed = (std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.subsec_nanos())
        .unwrap_or(12345))
        ^ 0x9E37_79B9;
    let mut pet = Pet::new(cfg.species, seed);
    pet.set_bubbles_enabled(cfg.bubbles);
    let stats = load_stats();
    let stats_saved_keys = stats.total_keys;
    pet.set_stats(stats);
    pet.set_day(today());
    let caps = CGEventSource::flags_state(CGEventSourceStateID::CombinedSessionState)
        .contains(CGEventFlags::MaskAlphaShift);
    pet.set_caps(caps);

    let status = NSStatusBar::systemStatusBar().statusItemWithLength(NSSquareStatusItemLength);
    let target = MenuTarget::new(mtm);

    let app = App {
        mtm,
        panel,
        view,
        layer,
        status,
        target,
        cfg,
        pet,
        renderer,
        backing,
        last_tick: Instant::now(),
        fast: false,
        frame_timer: None,
        tap: None,
        caps,
        drag: None,
        click_through: false,
        paused: false,
        user_visible: true,
        secure_checked: Instant::now(),
        tip_keys: u64::MAX,
        stats_saved_keys,
        stats_saved_at: Instant::now(),
    };
    APP.with(|cell| *cell.borrow_mut() = Some(app));

    with_app(|app| {
        app.start_listening(true);
        app.status_icon();
        app.refresh_status();
        app.render();
        app.panel.orderFrontRegardless();
        app.schedule_frame(FRAME_FAST, true);
    });

    let slow = RcBlock::new(|_: NonNull<NSTimer>| {
        with_app(|app| app.on_slow_tick());
    });
    // SAFETY: the block is retained by the timer, the timer by the run loop.
    let _slow_timer =
        unsafe { NSTimer::scheduledTimerWithTimeInterval_repeats_block(SLOW_TICK, true, &slow) };

    let mouse = RcBlock::new(|event: NonNull<NSEvent>| -> *mut NSEvent {
        // SAFETY: AppKit hands us a valid event for the duration of the call.
        let e = unsafe { event.as_ref() };
        if on_mouse(e) {
            null_mut()
        } else {
            event.as_ptr()
        }
    });
    let mask = NSEventMask::LeftMouseDown
        | NSEventMask::LeftMouseDragged
        | NSEventMask::LeftMouseUp
        | NSEventMask::RightMouseDown;
    // SAFETY: the handler returns the event it got, or null to swallow it.
    let _monitor = unsafe { NSEvent::addLocalMonitorForEventsMatchingMask_handler(mask, &mouse) };

    ns_app.run();
}

// ---------------------------------------------------------------------------
// Mouse: drag, click to pet, right click for the menu
// ---------------------------------------------------------------------------

/// Returns true when the event was ours and should not travel further.
fn on_mouse(e: &NSEvent) -> bool {
    let Some(mtm) = MainThreadMarker::new() else {
        return false;
    };
    let ours = with_app(|app| {
        e.window(mtm).is_some_and(|w| {
            std::ptr::eq(
                Retained::as_ptr(&w).cast::<u8>(),
                Retained::as_ptr(&app.panel).cast(),
            )
        })
    });
    if ours != Some(true) {
        return false;
    }
    let kind = e.r#type();
    if kind == NSEventType::RightMouseDown {
        // Build inside the borrow, track the menu outside of it: the menu runs
        // its own loop and its actions need the state again.
        if let Some((menu, view)) = with_app(|app| (app.build_menu(), app.view.clone())) {
            menu.popUpMenuPositioningItem_atLocation_inView(
                None,
                e.locationInWindow(),
                Some(&view),
            );
        }
        return true;
    }
    with_app(|app| {
        let cursor = NSEvent::mouseLocation();
        if kind == NSEventType::LeftMouseDown {
            app.drag = Some(Drag {
                start: cursor,
                origin: app.panel.frame().origin,
                moved: false,
            });
        } else if kind == NSEventType::LeftMouseDragged {
            if let Some(drag) = app.drag.as_mut() {
                let dx = cursor.x - drag.start.x;
                let dy = cursor.y - drag.start.y;
                if dx.abs() + dy.abs() > 4.0 {
                    drag.moved = true;
                }
                if drag.moved {
                    app.panel
                        .setFrameOrigin(NSPoint::new(drag.origin.x + dx, drag.origin.y + dy));
                }
            }
        } else if kind == NSEventType::LeftMouseUp {
            if let Some(drag) = app.drag.take() {
                if drag.moved {
                    app.remember_position();
                } else {
                    app.pet.click();
                    app.wake_fast();
                }
            }
        }
    });
    true
}

// ---------------------------------------------------------------------------
// Keyboard: listen-only Quartz event tap
// ---------------------------------------------------------------------------

unsafe extern "C-unwind" fn tap_callback(
    _proxy: CGEventTapProxy,
    kind: CGEventType,
    event: NonNull<CGEvent>,
    _user_info: *mut c_void,
) -> *mut CGEvent {
    // SAFETY: the event is valid for the duration of the callback.
    let ev = unsafe { event.as_ref() };
    autoreleasepool(|_| with_app(|app| app.on_key_event(kind, ev)));
    // Listen-only: the event always continues unchanged.
    event.as_ptr()
}

impl App {
    fn on_key_event(&mut self, kind: CGEventType, ev: &CGEvent) {
        if kind == CGEventType::TapDisabledByTimeout || kind == CGEventType::TapDisabledByUserInput
        {
            if let Some(tap) = &self.tap {
                if !self.paused {
                    CGEvent::tap_enable(tap, true);
                }
            }
            return;
        }
        let code =
            CGEvent::integer_value_field(Some(ev), CGEventField::KeyboardEventKeycode) as u16;
        let flags = CGEvent::flags(Some(ev));
        let vk = if kind == CGEventType::KeyDown {
            // Auto-repeat is ignored: only fresh presses move the paws.
            if CGEvent::integer_value_field(Some(ev), CGEventField::KeyboardEventAutorepeat) != 0 {
                return;
            }
            vk_from_mac(code)
        } else if kind == CGEventType::FlagsChanged {
            if code == KC_CAPS {
                let on = flags.contains(CGEventFlags::MaskAlphaShift);
                if on == self.caps {
                    return;
                }
                self.caps = on;
                Some(0x14)
            } else {
                // A modifier went down when its flag is now set.
                match mac_modifier_flag(code) {
                    Some(bit) if flags.0 & bit != 0 => vk_from_mac(code),
                    _ => None,
                }
            }
        } else {
            None
        };
        let Some(vk) = vk else {
            return;
        };
        if self.paused || self.pet.privacy() {
            return;
        }
        // Cmd+S saves on a Mac, so Command counts as Ctrl for the reactions.
        let ctrl =
            flags.contains(CGEventFlags::MaskCommand) || flags.contains(CGEventFlags::MaskControl);
        self.pet.key_down(vk, ctrl);
        self.wake_fast();
    }

    /// Creates the event tap, or re-enables / disables an existing one.
    fn start_listening(&mut self, on: bool) {
        if let Some(tap) = &self.tap {
            CGEvent::tap_enable(tap, on);
            return;
        }
        if !on {
            return;
        }
        if !CGPreflightListenEventAccess() {
            // Shows the system prompt once and lists CapyCat under
            // Privacy & Security > Input Monitoring.
            CGRequestListenEventAccess();
            self.pet.notice(i18n::NEED_PERMISSION, 9.0);
            return;
        }
        self.try_create_tap();
    }

    fn try_create_tap(&mut self) {
        let mask = (1u64 << CGEventType::KeyDown.0) | (1u64 << CGEventType::FlagsChanged.0);
        // SAFETY: the callback matches the expected signature and uses no
        // user data.
        let tap = unsafe {
            CGEvent::tap_create(
                CGEventTapLocation::SessionEventTap,
                CGEventTapPlacement::HeadInsertEventTap,
                CGEventTapOptions::ListenOnly,
                mask,
                Some(tap_callback),
                null_mut(),
            )
        };
        let Some(tap) = tap else {
            return;
        };
        let Some(source) = CFMachPort::new_run_loop_source(None, Some(&tap), 0) else {
            return;
        };
        if let Some(main) = CFRunLoop::main() {
            // SAFETY: a static constant exported by Core Foundation.
            main.add_source(Some(&source), unsafe { kCFRunLoopCommonModes });
        }
        CGEvent::tap_enable(&tap, !self.paused);
        self.tap = Some(tap);
    }

    /// The eyes close while macOS hides keystrokes (password fields).
    fn check_secure_input(&mut self) {
        self.secure_checked = Instant::now();
        // SAFETY: a side-effect free query.
        let secure = unsafe { IsSecureEventInputEnabled() } != 0;
        let on = self.cfg.password_guard && !self.paused && secure;
        if on != self.pet.privacy() {
            self.pet.set_privacy(on);
            self.wake_fast();
        }
    }

    // -- timers and drawing --------------------------------------------------

    fn schedule_frame(&mut self, secs: f64, fast: bool) {
        self.fast = fast;
        if let Some(old) = self.frame_timer.take() {
            old.invalidate();
        }
        let block = RcBlock::new(|_: NonNull<NSTimer>| {
            autoreleasepool(|_| with_app(|app| app.on_frame()));
        });
        // SAFETY: the block is retained by the timer.
        self.frame_timer = Some(unsafe {
            NSTimer::scheduledTimerWithTimeInterval_repeats_block(secs, true, &block)
        });
    }

    fn wake_fast(&mut self) {
        if !self.fast && self.user_visible {
            self.schedule_frame(FRAME_FAST, true);
        }
    }

    fn render(&mut self) {
        let opts = ArtOptions {
            tangerine: self.cfg.tangerine,
        };
        let pose = self.pet.pose();
        let speed = (pose.speed > 0).then(|| i18n::speed_label(pose.speed));
        self.renderer.present(
            &self.layer,
            self.pet.species(),
            pose,
            opts,
            self.pet.bubble(),
            speed.as_deref(),
        );
    }

    fn on_frame(&mut self) {
        let now = Instant::now();
        let dt = now.duration_since(self.last_tick).as_secs_f32();
        self.last_tick = now;
        if !self.user_visible {
            if self.fast {
                self.schedule_frame(FRAME_HIDDEN, false);
            }
            return;
        }
        if self.secure_checked.elapsed().as_millis() >= 250 {
            self.check_secure_input();
        }

        // Where the mouse is, relative to the head, in canvas units (y down).
        let s = self.cfg.scale() as f64;
        let frame = self.panel.frame();
        let cursor = NSEvent::mouseLocation();
        let hx = frame.origin.x + HEAD_CX as f64 * s;
        let hy = frame.origin.y + frame.size.height - HEAD_CY as f64 * s;
        let look = Some((((cursor.x - hx) / s) as f32, ((hy - cursor.y) / s) as f32));
        self.update_click_through(frame, cursor);

        if self.pet.update(dt.min(0.25), look) {
            self.render();
        }
        let busy = self.pet.is_busy();
        if busy != self.fast {
            self.schedule_frame(if busy { FRAME_FAST } else { FRAME_IDLE }, busy);
        }
    }

    fn update_click_through(&mut self, frame: NSRect, cursor: NSPoint) {
        if self.drag.is_some() {
            return;
        }
        let b = self.backing;
        let x = ((cursor.x - frame.origin.x) * b) as i32;
        let y = ((frame.origin.y + frame.size.height - cursor.y) * b) as i32;
        let through = self.renderer.alpha_at(x, y) < 24;
        if through != self.click_through {
            self.click_through = through;
            self.panel.setIgnoresMouseEvents(through);
        }
    }

    fn on_slow_tick(&mut self) {
        // Moved to a display with another pixel density?
        let backing = self.panel.backingScaleFactor().max(1.0);
        if (backing - self.backing).abs() > 0.01 {
            self.apply_scale();
        }
        if self.tap.is_none() && !self.paused && CGPreflightListenEventAccess() {
            self.try_create_tap();
        }
        self.check_secure_input();
        self.pet.set_day(today());
        let keys = self.pet.stats().today_keys;
        if keys / 25 != self.tip_keys / 25 || keys < self.tip_keys {
            self.refresh_status();
        }
        let total = self.pet.stats().total_keys;
        if total != self.stats_saved_keys && self.stats_saved_at.elapsed().as_secs() >= 30 {
            self.save_stats();
        }
    }

    fn apply_visibility(&mut self) {
        if self.user_visible {
            self.panel.orderFrontRegardless();
            self.last_tick = Instant::now();
            self.render();
            self.schedule_frame(FRAME_FAST, true);
        } else {
            self.panel.orderOut(None);
            self.schedule_frame(FRAME_HIDDEN, false);
        }
    }

    // -- geometry ------------------------------------------------------------

    fn apply_scale(&mut self) {
        let backing = self.panel.backingScaleFactor().max(1.0);
        let Some(renderer) = Renderer::new(self.cfg.scale() * backing as f32) else {
            return;
        };
        self.renderer = renderer;
        self.backing = backing;
        let s = self.cfg.scale() as f64;
        let (w, h) = (CANVAS_W as f64 * s, CANVAS_H as f64 * s);
        let old = self.panel.frame();
        // Keep the pet standing on the same spot (the origin is bottom-left).
        let x = old.origin.x + (old.size.width - w) / 2.0;
        self.panel.setFrame_display(
            NSRect::new(NSPoint::new(x, old.origin.y), NSSize::new(w, h)),
            true,
        );
        self.layer.setContentsScale(backing);
        self.layer.setFrame(self.view.bounds());
        self.ensure_on_screen();
        self.render();
        self.remember_position();
    }

    fn ensure_on_screen(&mut self) {
        let f = self.panel.frame();
        let center = NSPoint::new(
            f.origin.x + f.size.width / 2.0,
            f.origin.y + f.size.height / 2.0,
        );
        if !point_on_screen(self.mtm, center) {
            self.panel
                .setFrameOrigin(default_position(self.mtm, f.size.width, f.size.height));
        }
    }

    fn remember_position(&mut self) {
        let o = self.panel.frame().origin;
        self.cfg.x = Some(o.x.round() as i32);
        self.cfg.y = Some(o.y.round() as i32);
        self.save_config();
    }

    fn save_config(&self) {
        if let Some(path) = data_path("config.ini") {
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

    // -- menu bar ------------------------------------------------------------

    fn status_icon(&self) {
        let Some(button) = self.status.button(self.mtm) else {
            return;
        };
        let px = 36u32;
        let Some(mut pm) = Pixmap::new(px, px) else {
            return;
        };
        let opts = ArtOptions {
            tangerine: self.cfg.tangerine,
        };
        art::draw_icon(&mut pm.as_mut(), px, self.cfg.species, opts);
        let Some(cg) = render::image_of(&mut pm) else {
            return;
        };
        let image = NSImage::initWithCGImage_size(NSImage::alloc(), &cg, NSSize::new(18.0, 18.0));
        button.setImage(Some(&image));
    }

    /// Rebuilds the menu bar menu (check marks) and its tooltip.
    fn refresh_status(&mut self) {
        self.tip_keys = self.pet.stats().today_keys;
        let menu = self.build_menu();
        self.status.setMenu(Some(&menu));
        if let Some(button) = self.status.button(self.mtm) {
            let tip = i18n::tooltip(self.pet.stats().today_keys, self.paused);
            button.setToolTip(Some(&NSString::from_str(&tip)));
        }
    }

    fn item(&self, title: &str, tag: usize, checked: bool) -> Retained<NSMenuItem> {
        // SAFETY: `menuAction:` is implemented by the target set below.
        let item = unsafe {
            NSMenuItem::initWithTitle_action_keyEquivalent(
                NSMenuItem::alloc(self.mtm),
                &NSString::from_str(title),
                Some(sel!(menuAction:)),
                &NSString::from_str(""),
            )
        };
        let target: &AnyObject = &self.target;
        // SAFETY: the target lives as long as the app; menus hold it weakly.
        unsafe { item.setTarget(Some(target)) };
        item.setTag(tag as isize);
        if checked {
            item.setState(NSControlStateValueOn);
        }
        item
    }

    fn submenu(&self, title: &str, items: &[Retained<NSMenuItem>]) -> Retained<NSMenuItem> {
        let sub = NSMenu::new(self.mtm);
        for it in items {
            sub.addItem(it);
        }
        let holder = self.item(title, 0, false);
        holder.setSubmenu(Some(&sub));
        holder
    }

    fn build_menu(&self) -> Retained<NSMenu> {
        let mtm = self.mtm;
        let menu = NSMenu::new(mtm);
        menu.setAutoenablesItems(false);
        let sep = || NSMenuItem::separatorItem(mtm);

        if self.tap.is_none() {
            menu.addItem(&self.item(i18n::MENU_PERMISSION, ID_PERMISSION, false));
            menu.addItem(&sep());
        }

        let pets: Vec<_> = Species::ALL
            .into_iter()
            .enumerate()
            .map(|(i, sp)| self.item(i18n::pet_name(sp), ID_PET + i, self.cfg.species == sp))
            .collect();
        let title = format!("{}: {}", i18n::MENU_PET, i18n::pet_name(self.cfg.species));
        menu.addItem(&self.submenu(&title, &pets));
        menu.addItem(&sep());

        let sizes = [
            self.item(i18n::MENU_SIZE_SMALL, ID_SIZE_S, self.cfg.scale_pct == 75),
            self.item(i18n::MENU_SIZE_MEDIUM, ID_SIZE_M, self.cfg.scale_pct == 100),
            self.item(i18n::MENU_SIZE_LARGE, ID_SIZE_L, self.cfg.scale_pct == 150),
        ];
        menu.addItem(&self.submenu(i18n::MENU_SIZE, &sizes));
        menu.addItem(&self.item(i18n::MENU_BUBBLES, ID_BUBBLES, self.cfg.bubbles));
        menu.addItem(&self.item(i18n::MENU_ACCESSORY, ID_TANGERINE, self.cfg.tangerine));
        menu.addItem(&self.item(i18n::MENU_AUTOSTART_MAC, ID_AUTOSTART, autostart_enabled()));
        menu.addItem(&self.item(i18n::MENU_GUARD, ID_GUARD, self.cfg.password_guard));
        menu.addItem(&self.item(i18n::MENU_PAUSE, ID_PAUSE, self.paused));
        menu.addItem(&sep());
        let toggle = if self.user_visible {
            i18n::MENU_HIDE
        } else {
            i18n::MENU_SHOW
        };
        menu.addItem(&self.item(toggle, ID_TOGGLE, false));
        menu.addItem(&self.item(i18n::MENU_STATS, ID_STATS, false));
        menu.addItem(&self.item(i18n::MENU_ABOUT, ID_ABOUT, false));
        menu.addItem(&sep());
        menu.addItem(&self.item(i18n::MENU_QUIT, ID_QUIT, false));
        menu
    }

    fn command(&mut self, id: usize) -> After {
        match id {
            _ if (ID_PET..ID_PET + Species::ALL.len()).contains(&id) => {
                self.cfg.species = Species::ALL[id - ID_PET];
                self.pet.set_species(self.cfg.species);
                self.status_icon();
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
                self.status_icon();
                self.save_config();
            }
            ID_AUTOSTART => set_autostart(!autostart_enabled()),
            ID_GUARD => {
                self.cfg.password_guard = !self.cfg.password_guard;
                self.check_secure_input();
                self.save_config();
            }
            ID_PAUSE => {
                self.paused = !self.paused;
                self.start_listening(!self.paused);
                self.pet.set_paused(self.paused);
                self.check_secure_input();
            }
            ID_TOGGLE => {
                self.user_visible = !self.user_visible;
                self.apply_visibility();
            }
            ID_PERMISSION => {
                CGRequestListenEventAccess();
                open_url(PRIVACY_PANE);
            }
            ID_STATS => {
                return After::Alert {
                    title: i18n::STATS_TITLE,
                    text: i18n::stats_text(self.pet.stats()),
                    link: false,
                };
            }
            ID_ABOUT => {
                return After::Alert {
                    title: i18n::ABOUT_TITLE,
                    text: i18n::about_text(),
                    link: true,
                };
            }
            ID_QUIT => {
                self.save_config();
                self.save_stats();
                return After::Quit;
            }
            _ => return After::Nothing,
        }
        self.refresh_status();
        self.wake_fast();
        self.render();
        After::Nothing
    }
}

// ---------------------------------------------------------------------------
// Helpers
// ---------------------------------------------------------------------------

fn home() -> Option<PathBuf> {
    std::env::var_os("HOME").map(PathBuf::from)
}

/// `~/Library/Application Support/CapyCat/<file>`.
fn data_path(file: &str) -> Option<PathBuf> {
    let dir = home()?.join("Library/Application Support/CapyCat");
    let _ = std::fs::create_dir_all(&dir);
    Some(dir.join(file))
}

fn load_config() -> Config {
    data_path("config.ini")
        .and_then(|p| std::fs::read_to_string(p).ok())
        .map(|t| Config::parse(&t))
        .unwrap_or_default()
}

fn load_stats() -> Stats {
    data_path("stats.ini")
        .and_then(|p| std::fs::read_to_string(p).ok())
        .map(|t| Stats::parse(&t))
        .unwrap_or_default()
}

/// Today's local date as `yyyymmdd`.
fn today() -> Day {
    let units = NSCalendarUnit::Year | NSCalendarUnit::Month | NSCalendarUnit::Day;
    let c = NSCalendar::currentCalendar().components_fromDate(units, &NSDate::now());
    (c.year() * 10000 + c.month() * 100 + c.day()) as Day
}

fn point_on_screen(mtm: MainThreadMarker, p: NSPoint) -> bool {
    NSScreen::screens(mtm).iter().any(|s| {
        let f = s.frame();
        p.x >= f.origin.x
            && p.x < f.origin.x + f.size.width
            && p.y >= f.origin.y
            && p.y < f.origin.y + f.size.height
    })
}

/// Bottom-right corner of the main screen, above the Dock.
fn default_position(mtm: MainThreadMarker, w: f64, h: f64) -> NSPoint {
    let _ = h;
    match NSScreen::mainScreen(mtm) {
        Some(screen) => {
            let f = screen.visibleFrame();
            NSPoint::new(f.origin.x + f.size.width - w - 24.0, f.origin.y + 4.0)
        }
        None => NSPoint::new(100.0, 100.0),
    }
}

fn initial_position(mtm: MainThreadMarker, cfg: &Config, w: f64, h: f64) -> NSPoint {
    if let (Some(x), Some(y)) = (cfg.x, cfg.y) {
        let p = NSPoint::new(x as f64, y as f64);
        if point_on_screen(mtm, NSPoint::new(p.x + w / 2.0, p.y + h / 2.0)) {
            return p;
        }
    }
    default_position(mtm, w, h)
}

// -- login item: a per-user LaunchAgent --------------------------------------

const AGENT_LABEL: &str = "ua.capycat.agent";

fn agent_path() -> Option<PathBuf> {
    Some(home()?.join(format!("Library/LaunchAgents/{AGENT_LABEL}.plist")))
}

fn autostart_enabled() -> bool {
    agent_path().is_some_and(|p| p.exists())
}

fn xml_escape(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}

fn set_autostart(on: bool) {
    let Some(path) = agent_path() else {
        return;
    };
    if !on {
        let _ = std::fs::remove_file(path);
        return;
    }
    let Ok(exe) = std::env::current_exe() else {
        return;
    };
    let plist = format!(
        r#"<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
    <key>Label</key>
    <string>{AGENT_LABEL}</string>
    <key>ProgramArguments</key>
    <array>
        <string>{}</string>
    </array>
    <key>RunAtLoad</key>
    <true/>
    <key>ProcessType</key>
    <string>Interactive</string>
</dict>
</plist>
"#,
        xml_escape(&exe.display().to_string())
    );
    if let Some(dir) = path.parent() {
        let _ = std::fs::create_dir_all(dir);
    }
    let _ = std::fs::write(path, plist);
}
