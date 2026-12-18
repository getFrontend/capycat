//! Generates `assets/capycat.ico` (PNG-compressed ICO) from the vector art:
//! `cargo run --example gen_icon`.
//!
//! With `iconset <dir>` it writes a macOS `.iconset` folder instead, ready for
//! `iconutil -c icns <dir>`: `cargo run --example gen_icon -- iconset CapyCat.iconset`.

use capycat::art::{draw_icon, ArtOptions};
use capycat::pet::Species;
use tiny_skia::Pixmap;

fn icon_png(size: u32) -> Vec<u8> {
    let mut pm = Pixmap::new(size, size).unwrap();
    draw_icon(
        &mut pm.as_mut(),
        size,
        Species::Capybara,
        ArtOptions { tangerine: true },
    );
    pm.encode_png().unwrap()
}

fn write_iconset(dir: &str) {
    std::fs::create_dir_all(dir).unwrap();
    for base in [16u32, 32, 128, 256, 512] {
        for (factor, suffix) in [(1u32, ""), (2, "@2x")] {
            let name = format!("{dir}/icon_{base}x{base}{suffix}.png");
            std::fs::write(&name, icon_png(base * factor)).unwrap();
        }
    }
    println!("wrote {dir}");
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if args.first().map(String::as_str) == Some("iconset") {
        write_iconset(args.get(1).map(String::as_str).unwrap_or("CapyCat.iconset"));
        return;
    }
    let sizes = [16u32, 24, 32, 48, 64, 128, 256];
    let pngs: Vec<Vec<u8>> = sizes.iter().map(|&s| icon_png(s)).collect();

    let mut out = Vec::new();
    out.extend_from_slice(&[0, 0, 1, 0]);
    out.extend_from_slice(&(sizes.len() as u16).to_le_bytes());
    let mut offset = 6 + 16 * sizes.len() as u32;
    for (s, png) in sizes.iter().zip(&pngs) {
        let dim = if *s >= 256 { 0 } else { *s as u8 };
        out.extend_from_slice(&[dim, dim, 0, 0]);
        out.extend_from_slice(&1u16.to_le_bytes());
        out.extend_from_slice(&32u16.to_le_bytes());
        out.extend_from_slice(&(png.len() as u32).to_le_bytes());
        out.extend_from_slice(&offset.to_le_bytes());
        offset += png.len() as u32;
    }
    for png in &pngs {
        out.extend_from_slice(png);
    }
    std::fs::create_dir_all("assets").unwrap();
    std::fs::write("assets/capycat.ico", out).unwrap();
    println!("wrote assets/capycat.ico");
}
