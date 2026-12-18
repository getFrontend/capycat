//! Renders sample poses to PNG files: `cargo run --example preview -- out_dir`.

use capycat::art::{bubble_tip, draw_bubble, draw_icon, draw_pet, ArtOptions};
use capycat::pet::*;
use tiny_skia::{Color, Pixmap, Transform};

fn main() {
    let out = std::env::args().nth(1).unwrap_or_else(|| "preview".into());
    std::fs::create_dir_all(&out).unwrap();
    let scale = 2.0;
    let opts = ArtOptions { tangerine: true };
    let step = |pet: &mut Pet, secs: f32| {
        for _ in 0..(secs * 60.0) as usize {
            pet.update(1.0 / 60.0, None);
        }
    };
    for (name, species) in [("capybara", Species::Capybara), ("cat", Species::Cat)] {
        let snap = |tag: &str, pet: &Pet| {
            shot(
                &out,
                &format!("{name}_{tag}"),
                species,
                pet.pose(),
                opts,
                scale,
                None,
            );
        };
        let mut pet = Pet::new(species, 42);
        step(&mut pet, 2.0);
        snap("idle", &pet);

        // Typing: a burst of keys on both hands.
        for (n, key) in "HELLOWORLD".bytes().enumerate() {
            pet.key_down(key as u32, false);
            for _ in 0..4 {
                pet.update(1.0 / 60.0, Some((120.0, -40.0)));
            }
            if n == 3 {
                snap("typing", &pet);
            }
        }

        // Happy click with hearts.
        pet.click();
        step(&mut pet, 0.35);
        snap("happy", &pet);

        // Password field: paws over the eyes.
        pet.set_privacy(true);
        step(&mut pet, 0.7);
        snap("privacy", &pet);
        pet.set_privacy(false);
        step(&mut pet, 4.0);

        // Enter: paw print.
        pet.key_down(0x0D, false);
        step(&mut pet, 0.2);
        snap("enter", &pet);

        // Very fast typing: focused, tongue out, sweat drop.
        let mut fast = Pet::new(species, 9);
        for i in 0..14 * 8 {
            fast.key_down(b"ASDFJKL"[i % 7] as u32, false);
            for _ in 0..2 {
                fast.update(1.0 / 16.0, None);
            }
        }
        snap("focus", &fast);

        // Many Backspaces: worried.
        let mut oops = Pet::new(species, 11);
        step(&mut oops, 5.0);
        for _ in 0..4 {
            oops.key_down(0x08, false);
            step(&mut oops, 0.15);
        }
        step(&mut oops, 0.6);
        snap("worry", &oops);

        // Caps Lock: startled.
        let mut caps = Pet::new(species, 13);
        step(&mut caps, 5.0);
        caps.key_down(0x14, false);
        step(&mut caps, 0.25);
        snap("surprise", &caps);

        // Asleep, with a "Z".
        let mut sleeper = Pet::new(species, 7);
        for _ in 0..(150 * 10) {
            sleeper.update(0.1, None);
        }
        snap("sleep", &sleeper);

        // Icon.
        let mut pm = Pixmap::new(128, 128).unwrap();
        draw_icon(&mut pm.as_mut(), 128, species, opts);
        pm.save_png(format!("{out}/{name}_icon.png")).unwrap();
    }
}

fn shot(
    out: &str,
    name: &str,
    species: Species,
    pose: &Pose,
    opts: ArtOptions,
    s: f32,
    bubble: Option<&str>,
) {
    let w = (CANVAS_W * s) as u32;
    let h = (CANVAS_H * s) as u32;
    let mut pm = Pixmap::new(w, h).unwrap();
    pm.fill(Color::from_rgba8(224, 232, 240, 255));
    let ts = Transform::from_scale(s, s);
    draw_pet(&mut pm.as_mut(), ts, species, pose, opts);
    if bubble.is_some() {
        draw_bubble(
            &mut pm.as_mut(),
            ts,
            (50.0, 8.0, 180.0, 40.0),
            bubble_tip(species),
        );
    }
    pm.save_png(format!("{out}/{name}.png")).unwrap();
}
