//! Measures how long one frame takes to draw: `cargo run --release --example bench`.

use capycat::art::{draw_pet_cached, ArtCache, ArtOptions};
use capycat::pet::*;
use std::time::Instant;
use tiny_skia::{Pixmap, Transform};

fn main() {
    let scale = 1.5;
    let (w, h) = ((CANVAS_W * scale) as u32, (CANVAS_H * scale) as u32);
    let mut pm = Pixmap::new(w, h).unwrap();
    let opts = ArtOptions { tangerine: true };
    let mut cache = ArtCache::default();
    for species in [Species::Capybara, Species::Cat] {
        let mut pet = Pet::new(species, 3);
        let frames = 600;
        let start = Instant::now();
        for i in 0..frames {
            if i % 6 == 0 {
                pet.key_down(b'A' as u32 + (i % 26) as u32, false);
            }
            pet.update(1.0 / 60.0, None);
            pm.fill(tiny_skia::Color::TRANSPARENT);
            draw_pet_cached(
                &mut pm.as_mut(),
                Transform::from_scale(scale, scale),
                species,
                pet.pose(),
                opts,
                &mut cache,
            );
        }
        let ms = start.elapsed().as_secs_f64() * 1000.0 / frames as f64;
        println!("{species:?}: {ms:.2} ms per frame at {w}x{h}");
    }
}
