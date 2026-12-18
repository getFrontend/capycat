//! Preview sheet of the new hero sketches: `cargo run --example heroes_preview -- out.png`.

use capycat::art::heroes::{draw_hero, Hero};
use capycat::art::{draw_pet, ArtOptions};
use capycat::pet::*;
use tiny_skia::{Color, Pixmap, PixmapPaint, Transform};

fn poses() -> Vec<Pose> {
    let step = |pet: &mut Pet, secs: f32| {
        for _ in 0..(secs * 60.0) as usize {
            pet.update(1.0 / 60.0, None);
        }
    };
    let mut pet = Pet::new(Species::Cat, 42);
    step(&mut pet, 2.0);
    let idle = *pet.pose();
    for key in "HELLO".bytes() {
        pet.key_down(key as u32, false);
        for _ in 0..4 {
            pet.update(1.0 / 60.0, Some((120.0, -40.0)));
        }
    }
    let typing = *pet.pose();
    pet.click();
    step(&mut pet, 0.35);
    let happy = *pet.pose();
    vec![idle, typing, happy]
}

fn main() {
    let out = std::env::args()
        .nth(1)
        .unwrap_or_else(|| "heroes.png".into());
    let s: f32 = std::env::args()
        .nth(2)
        .and_then(|v| v.parse().ok())
        .unwrap_or(1.0);
    let (w, h) = ((CANVAS_W * s) as u32, (CANVAS_H * s) as u32);
    let poses = poses();
    let heroes = [Hero::Dog, Hero::Panda, Hero::Duck, Hero::Pig];
    // One row per hero, three poses each, plus Kapi and Murko for scale.
    let mut sheet = Pixmap::new(w * 3, h * 5).unwrap();
    sheet.fill(Color::from_rgba8(224, 232, 240, 255));
    // Each tile is drawn on its own canvas, exactly as big as the app's.
    let mut tile = |col: u32, row: u32, draw: &dyn Fn(&mut Pixmap)| {
        let mut pm = Pixmap::new(w, h).unwrap();
        draw(&mut pm);
        sheet.draw_pixmap(
            (col * w) as i32,
            (row * h) as i32,
            pm.as_ref(),
            &PixmapPaint::default(),
            Transform::identity(),
            None,
        );
    };
    let ts = Transform::from_scale(s, s);
    for (row, hero) in heroes.iter().enumerate() {
        for (col, pose) in poses.iter().enumerate() {
            tile(col as u32, row as u32, &|pm| {
                draw_hero(&mut pm.as_mut(), ts, *hero, pose)
            });
        }
    }
    let opts = ArtOptions { tangerine: true };
    tile(0, 4, &|pm| {
        draw_pet(&mut pm.as_mut(), ts, Species::Capybara, &poses[0], opts)
    });
    tile(1, 4, &|pm| {
        draw_pet(&mut pm.as_mut(), ts, Species::Cat, &poses[0], opts)
    });
    sheet.save_png(&out).unwrap();
}
