//! CapyCat: a tiny Ukrainian desktop typing pet.
//!
//! * [`pet`]    – platform independent brain (state machine, pose)
//! * [`art`]    – vector artwork drawn with tiny-skia
//! * [`i18n`]   – Ukrainian strings and plural rules
//! * [`config`] – settings file
//! * [`stats`]  – typing counters, records and streaks
//! * `win`      – Windows shell: layered window, Raw Input, tray (Windows only)

pub mod art;
pub mod config;
pub mod i18n;
pub mod pet;
pub mod stats;

#[cfg(windows)]
pub mod win;
