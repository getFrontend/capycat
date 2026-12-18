#![cfg_attr(windows, windows_subsystem = "windows")]

#[cfg(windows)]
fn main() {
    capycat::win::run();
}

#[cfg(not(windows))]
fn main() {
    eprintln!("CapyCat працює лише у Windows / CapyCat runs on Windows only.");
    eprintln!("Preview the artwork with: cargo run --example preview");
}
