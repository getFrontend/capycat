//! Generates `assets/capycat.ico` (PNG-compressed ICO) from the vector art:
//! `cargo run --example gen_icon`.

use capycat::art::{draw_icon, ArtOptions};
use capycat::pet::Species;
use tiny_skia::Pixmap;

fn main() {
    let sizes = [16u32, 24, 32, 48, 64, 128, 256];
    let pngs: Vec<Vec<u8>> = sizes
        .iter()
        .map(|&s| {
            let mut pm = Pixmap::new(s, s).unwrap();
            draw_icon(
                &mut pm.as_mut(),
                s,
                Species::Capybara,
                ArtOptions { tangerine: true },
            );
            pm.encode_png().unwrap()
        })
        .collect();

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
