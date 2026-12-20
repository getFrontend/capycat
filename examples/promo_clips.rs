//! Renders the pet animation clips used by the promo video:
//! `cargo run --release --example promo_clips -- <out-dir>`.
//!
//! Every clip is a scripted run of the real pet brain (`Pet`) drawn by the
//! real renderer, written as transparent PNG frames at 60 fps, plus a
//! `meta.json` with the speech bubble, the speed readout and how many scripted
//! characters were typed by each frame. Bubbles and the speed text are drawn
//! later by the video page, like the platform layer does in the app.

use capycat::art::{draw_pet_cached, ArtCache, ArtOptions};
use capycat::i18n;
use capycat::pet::*;
use std::fmt::Write as _;
use std::path::Path;
use tiny_skia::{Color, Pixmap, Transform};

const FPS: f32 = 60.0;

#[derive(Clone)]
enum Ev {
    Key(u32, bool),
    /// A scripted character: counts toward `typed` in the metadata.
    Char(u32),
    Click,
    Privacy(bool),
    Say(&'static str, f32),
}

struct Clip {
    name: &'static str,
    species: Species,
    secs: f32,
    scale: f32,
    /// Seconds simulated (not written) before the first frame.
    preroll: f32,
    events: Vec<(f32, Ev)>,
    /// Cursor relative to the head, in logical pixels.
    cursor: Option<(f32, f32)>,
}

/// Physical key (Windows virtual key) for a character on the Ukrainian
/// layout, plus whether Shift is needed.
fn vk_of(c: char) -> (u32, bool) {
    const UA: [(&str, u32); 33] = [
        ("йЙ", b'Q' as u32),
        ("цЦ", b'W' as u32),
        ("уУ", b'E' as u32),
        ("кК", b'R' as u32),
        ("еЕ", b'T' as u32),
        ("нН", b'Y' as u32),
        ("гГ", b'U' as u32),
        ("шШ", b'I' as u32),
        ("щЩ", b'O' as u32),
        ("зЗ", b'P' as u32),
        ("хХ", 0xDB),
        ("їЇ", 0xDD),
        ("фФ", b'A' as u32),
        ("іІ", b'S' as u32),
        ("вВ", b'D' as u32),
        ("аА", b'F' as u32),
        ("пП", b'G' as u32),
        ("рР", b'H' as u32),
        ("оО", b'J' as u32),
        ("лЛ", b'K' as u32),
        ("дД", b'L' as u32),
        ("жЖ", 0xBA),
        ("єЄ", 0xDE),
        ("яЯ", b'Z' as u32),
        ("чЧ", b'X' as u32),
        ("сС", b'C' as u32),
        ("мМ", b'V' as u32),
        ("иИ", b'B' as u32),
        ("тТ", b'N' as u32),
        ("ьЬ", b'M' as u32),
        ("бБ", 0xBC),
        ("юЮ", 0xBE),
        ("ґҐ", 0xDC),
    ];
    for (pair, vk) in UA {
        let mut it = pair.chars();
        let (lo, hi) = (it.next().unwrap(), it.next().unwrap());
        if c == lo {
            return (vk, false);
        }
        if c == hi {
            return (vk, true);
        }
    }
    match c {
        ' ' => (0x20, false),
        '\n' => (0x0D, false),
        '.' => (0xBF, false),
        ',' => (0xBF, true),
        '!' => (0x31, true),
        '?' => (0x37, true),
        '\'' => (0xDE, false),
        _ => (0x20, false),
    }
}

/// Types `text` starting at `t0`, `cps` characters per second, with a little
/// human rhythm. Returns the time after the last character.
fn type_text(events: &mut Vec<(f32, Ev)>, t0: f32, cps: f32, text: &str, seed: u32) -> f32 {
    let mut t = t0;
    let mut r = seed | 1;
    for c in text.chars() {
        let (vk, shift) = vk_of(c);
        if shift {
            events.push((t - 0.04, Ev::Key(0x10, false)));
        }
        events.push((t, Ev::Char(vk)));
        r ^= r << 13;
        r ^= r >> 17;
        r ^= r << 5;
        let jitter = 0.7 + (r % 1000) as f32 / 1000.0 * 0.6;
        let pause = if c == ' ' { 1.25 } else { 1.0 };
        t += jitter * pause / cps;
    }
    t
}

fn clips() -> Vec<Clip> {
    let mut out = Vec::new();

    // Kapi appears and says hello.
    out.push(Clip {
        name: "kapi_hello",
        species: Species::Capybara,
        secs: 6.0,
        scale: 3.0,
        preroll: 1.0,
        events: vec![(2.1, Ev::Say(i18n::greeting(Species::Capybara), 4.6))],
        cursor: Some((-160.0, -40.0)),
    });

    // Kapi types a line, hits Enter and saves.
    let mut ev = Vec::new();
    let end = type_text(&mut ev, 0.5, 7.0, "Привіт, світ! Сьогодні пишемо разом.", 7);
    ev.push((end + 0.25, Ev::Char(0x0D)));
    ev.push((end + 0.85, Ev::Key(0x11, false)));
    ev.push((end + 0.95, Ev::Key(0x53, true)));
    out.push(Clip {
        name: "kapi_type",
        species: Species::Capybara,
        secs: 8.0,
        scale: 3.2,
        preroll: 0.5,
        events: ev,
        cursor: None,
    });

    // Moods.
    let mut ev = Vec::new();
    // Fast typing from well before the clip, so focus is already on.
    type_text(
        &mut ev,
        0.2,
        8.0,
        "швидкий рудий котик стрибає через лінивого пса і друкує ще швидше без зупинки поки не стане чемпіоном",
        3,
    );
    out.push(Clip {
        name: "mood_focus",
        species: Species::Cat,
        secs: 8.0,
        scale: 2.0,
        preroll: 4.5,
        events: ev,
        cursor: None,
    });

    let mut ev = Vec::new();
    let t = type_text(&mut ev, 0.0, 6.0, "гав гав", 5);
    ev.push((t + 0.1, Ev::Key(0x14, false)));
    let t = type_text(&mut ev, t + 0.5, 5.0, "ГАВ", 9);
    ev.push((t + 0.9, Ev::Key(0x14, false)));
    let t = type_text(&mut ev, t + 1.3, 6.0, "гав", 15);
    ev.push((t + 0.5, Ev::Key(0x14, false)));
    out.push(Clip {
        name: "mood_caps",
        species: Species::Dog,
        secs: 8.0,
        scale: 2.0,
        preroll: 0.3,
        events: ev,
        cursor: Some((40.0, -120.0)),
    });

    let mut ev = Vec::new();
    let t = type_text(&mut ev, 0.2, 6.0, "бамбукк", 11);
    let mut bt = t + 0.3;
    for _ in 0..6 {
        ev.push((bt, Ev::Key(0x08, false)));
        bt += 0.16;
    }
    let t = type_text(&mut ev, bt + 0.6, 5.0, "бамбук", 13);
    let mut bt = t + 0.4;
    for _ in 0..4 {
        ev.push((bt, Ev::Key(0x08, false)));
        bt += 0.18;
    }
    out.push(Clip {
        name: "mood_worry",
        species: Species::Panda,
        secs: 8.0,
        scale: 2.0,
        preroll: 1.4,
        events: ev,
        cursor: None,
    });

    out.push(Clip {
        name: "mood_happy",
        species: Species::Pig,
        secs: 8.0,
        scale: 2.0,
        preroll: 1.0,
        events: vec![(1.5, Ev::Click), (4.6, Ev::Click)],
        cursor: Some((0.0, -200.0)),
    });

    // Murko and the password field.
    let mut ev = Vec::new();
    let t = type_text(&mut ev, 0.2, 7.0, "мурко", 21);
    ev.push((t + 0.1, Ev::Key(0x09, false)));
    ev.push((t + 0.5, Ev::Privacy(true)));
    // Keys in the password field are ignored by the pet.
    type_text(&mut ev, t + 0.9, 6.0, "секрет123", 23);
    out.push(Clip {
        name: "murko_privacy",
        species: Species::Cat,
        secs: 6.0,
        scale: 3.0,
        preroll: 0.6,
        events: ev,
        cursor: None,
    });

    // One clip per hero: gentle typing and a pat on the head.
    let lines = [
        "добрий день",
        "кава і код",
        "друкуємо разом",
        "ще один рядок",
        "пухнасто і швидко",
        "україна понад усе",
    ];
    for (i, species) in Species::ALL.into_iter().enumerate() {
        let mut ev = Vec::new();
        let t = type_text(&mut ev, 0.3 + i as f32 * 0.17, 5.0, lines[i], 31 + i as u32);
        ev.push((t + 0.4, Ev::Click));
        type_text(&mut ev, t + 2.4, 5.0, lines[(i + 2) % 6], 41 + i as u32);
        out.push(Clip {
            name: ["hero_capy", "hero_cat", "hero_dog", "hero_panda", "hero_duck", "hero_pig"][i],
            species,
            secs: 8.0,
            scale: 2.4,
            preroll: 1.0,
            events: ev,
            cursor: Some((0.0, 60.0)),
        });
    }
    out
}

fn render(clip: &Clip, root: &Path) {
    let dir = root.join(clip.name);
    std::fs::create_dir_all(&dir).unwrap();
    let mut pet = Pet::new(clip.species, 7 + clip.name.len() as u32);
    pet.set_bubbles_enabled(false);
    pet.set_bubbles_enabled(true);
    let mut events = clip.events.clone();
    events.sort_by(|a, b| a.0.partial_cmp(&b.0).unwrap());
    let mut next = 0;
    let dt = 1.0 / FPS;
    let total = ((clip.preroll + clip.secs) * FPS).round() as usize;
    let first = (clip.preroll * FPS).round() as usize;
    let (w, h) = (
        (CANVAS_W * clip.scale).ceil() as u32,
        (CANVAS_H * clip.scale).ceil() as u32,
    );
    let mut pm = Pixmap::new(w, h).unwrap();
    let mut cache = ArtCache::default();
    let opts = ArtOptions { tangerine: true };
    let mut typed = 0u32;
    let mut bubble_age = 0.0f32;
    let mut last_bubble: Option<String> = None;
    let mut meta = String::from("{\"fps\":60,\"w\":");
    let _ = write!(meta, "{w},\"h\":{h},\"scale\":{},\"frames\":[", clip.scale);
    for i in 0..total {
        let t = i as f32 * dt;
        while next < events.len() && events[next].0 <= t {
            match &events[next].1 {
                Ev::Key(vk, ctrl) => pet.key_down(*vk, *ctrl),
                Ev::Char(vk) => {
                    pet.key_down(*vk, false);
                    typed += 1;
                }
                Ev::Click => pet.click(),
                Ev::Privacy(on) => pet.set_privacy(*on),
                Ev::Say(text, secs) => pet.notice(text, *secs),
            }
            next += 1;
        }
        pet.update(dt, clip.cursor);
        let bubble = pet.bubble().map(str::to_string);
        if bubble != last_bubble {
            bubble_age = 0.0;
            last_bubble = bubble.clone();
        } else {
            bubble_age += dt;
        }
        if i < first {
            continue;
        }
        pm.fill(Color::TRANSPARENT);
        draw_pet_cached(
            &mut pm.as_mut(),
            Transform::from_scale(clip.scale, clip.scale),
            clip.species,
            pet.pose(),
            opts,
            &mut cache,
        );
        pm.save_png(dir.join(format!("{:04}.png", i - first))).unwrap();
        if i > first {
            meta.push(',');
        }
        let b = match &bubble {
            Some(text) => format!("\"{}\"", text.replace('"', "\\\"")),
            None => "null".into(),
        };
        let _ = write!(
            meta,
            "{{\"b\":{b},\"a\":{bubble_age:.3},\"s\":{},\"k\":{typed},\"c\":{:.3}}}",
            pet.pose().speed,
            pet.pose().cover
        );
    }
    meta.push_str("]}");
    std::fs::write(dir.join("meta.json"), meta).unwrap();
    println!("{}: {} frames {}x{}", clip.name, total - first, w, h);
}

fn main() {
    let out = std::env::args().nth(1).unwrap_or_else(|| "promo-clips".into());
    let only: Vec<String> = std::env::args().skip(2).collect();
    let root = Path::new(&out).to_path_buf();
    let clips: Vec<Clip> = clips()
        .into_iter()
        .filter(|c| only.is_empty() || only.iter().any(|o| o == c.name))
        .collect();
    let threads = std::thread::available_parallelism()
        .map(|n| n.get())
        .unwrap_or(4);
    let queue = std::sync::Mutex::new(clips.into_iter());
    std::thread::scope(|s| {
        for _ in 0..threads {
            s.spawn(|| loop {
                let clip = queue.lock().unwrap().next();
                match clip {
                    Some(c) => render(&c, &root),
                    None => break,
                }
            });
        }
    });
}
