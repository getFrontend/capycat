//! CapyCat: a tiny Ukrainian desktop typing pet.
//!
//! * [`pet`]    – platform independent brain (state machine, pose)
//! * [`art`]    – vector artwork drawn with tiny-skia
//! * [`i18n`]   – Ukrainian strings and plural rules
//! * [`config`] – settings file
//! * [`stats`]  – typing counters, records and streaks
//! * [`keys`]   – key code translation between platforms
//! * `win`      – Windows shell: layered window, Raw Input, tray (Windows only)
//! * `mac`      – macOS shell: floating panel, event tap, menu bar (macOS only)

pub mod art;
pub mod config;
pub mod i18n;
pub mod keys;
pub mod pet;
pub mod stats;

#[cfg(windows)]
pub mod win;

#[cfg(target_os = "macos")]
pub mod mac;
