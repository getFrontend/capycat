//! Renders sample poses to PNG files: `cargo run --example preview -- out_dir`.

use capycat::art::{bubble_tip, draw_bubble, draw_icon, draw_pet, ArtOptions};
use capycat::pet::*;
use tiny_skia::{Color, Pixmap, Transform};

fn main() {
    let out = std::env::args().nth(1).unwrap_or_else(|| "preview".into());
    std::fs::create_dir_all(&out).unwrap();
    let scale = 2.0;
    let opts = ArtOptions { tangerine: true };
    for (name, species) in [("capybara", Species::Capybara), ("cat", Species::Cat)] {
        let mut pet = Pet::new(species, 42);
        for i in 0..40 {
            pet.update(0.05, None);
            let _ = i;
        }
        // Idle.
        shot(
            &out,
            &format!("{name}_idle"),
            species,
            pet.pose(),
            opts,
            scale,
            None,
        );
        // Typing: a burst of keys on both hands.
        for (n, key) in "HELLOWORLD".bytes().enumerate() {
            pet.key_down(key as u32, false);
            for _ in 0..4 {
                pet.update(1.0 / 60.0, Some((120.0, -40.0)));
            }
            if n == 3 {
                shot(
                    &out,
                    &format!("{name}_typing"),
                    species,
                    pet.pose(),
                    opts,
                    scale,
                    None,
                );
            }
        }
        // Happy click.
        pet.click();
        for _ in 0..3 {
            pet.update(1.0 / 60.0, None);
        }
        shot(
            &out,
            &format!("{name}_happy"),
            species,
            pet.pose(),
            opts,
            scale,
            None,
        );
        // Password field: paws over the eyes.
        pet.set_privacy(true);
        for _ in 0..40 {
            pet.update(1.0 / 60.0, None);
        }
        shot(
            &out,
            &format!("{name}_privacy"),
            species,
            pet.pose(),
            opts,
            scale,
            None,
        );
        pet.set_privacy(false);
        // Enter: paw print.
        for _ in 0..80 {
            pet.update(0.05, None);
        }
        pet.key_down(0x0D, false);
        pet.key_down(0x14, false);
        for _ in 0..12 {
            pet.update(1.0 / 60.0, None);
        }
        shot(
            &out,
            &format!("{name}_enter"),
            species,
            pet.pose(),
            opts,
            scale,
            None,
        );
        // Asleep.
        let mut sleeper = Pet::new(species, 7);
        for _ in 0..(150 * 10) {
            sleeper.update(0.1, None);
        }
        shot(
            &out,
            &format!("{name}_sleep"),
            species,
            sleeper.pose(),
            opts,
            scale,
            None,
        );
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
