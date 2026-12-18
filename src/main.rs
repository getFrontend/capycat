#![cfg_attr(windows, windows_subsystem = "windows")]

#[cfg(windows)]
fn main() {
    capycat::win::run();
}

#[cfg(target_os = "macos")]
fn main() {
    capycat::mac::run();
}

#[cfg(not(any(windows, target_os = "macos")))]
fn main() {
    eprintln!("CapyCat працює у Windows та macOS / CapyCat runs on Windows and macOS.");
    eprintln!("Preview the artwork with: cargo run --example preview");
}
