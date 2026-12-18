//! Sketches of new heroes (dog Sirko, panda Leia, duckling Sonia, piglet
//! Mila), drawn with the same toolkit as Kapi and Murko. Preview only: the
//! app does not offer them yet.

use super::*;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Hero {
    Dog,
    Panda,
    Duck,
    Pig,
}

impl Hero {
    pub fn of(species: Species) -> Option<Hero> {
        match species {
            Species::Dog => Some(Hero::Dog),
            Species::Panda => Some(Hero::Panda),
            Species::Duck => Some(Hero::Duck),
            Species::Pig => Some(Hero::Pig),
            Species::Capybara | Species::Cat => None,
        }
    }
}

/// Head only, for icons.
pub(super) fn draw_head(pen: &mut Pen, ts: Transform, hero: Hero, pose: &Pose) {
    match hero {
        Hero::Dog => dog_head(pen, ts, pose),
        Hero::Panda => panda_head(pen, ts, pose),
        Hero::Duck => duck_head(pen, ts, pose),
        Hero::Pig => pig_head(pen, ts, pose),
    }
}

struct Look {
    body: u32,
    belly: u32,
    arm: u32,
    paw: u32,
    outline: u32,
}

fn look(hero: Hero) -> Look {
    match hero {
        Hero::Dog => Look {
            body: 0x9C958D,
            belly: 0xE9E2D6,
            arm: 0x9C958D,
            paw: 0xEDE6DC,
            outline: 0x3F3A36,
        },
        Hero::Panda => Look {
            body: 0xF4F1EA,
            belly: 0xFFFFFF,
            arm: 0x2E2E34,
            paw: 0x2E2E34,
            outline: 0x26262B,
        },
        Hero::Duck => Look {
            body: 0xFFD54A,
            belly: 0xFFF0A0,
            arm: 0xFFCC33,
            paw: 0xFFD54A,
            outline: 0x8A5A10,
        },
        Hero::Pig => Look {
            body: 0xF6AEBB,
            belly: 0xFFD5DC,
            arm: 0xF6AEBB,
            paw: 0xF6AEBB,
            outline: 0x8E3F52,
        },
    }
}

/// Whole hero at the keyboard, like [`draw_pet`].
pub fn draw_hero(pm: &mut PixmapMut, base: Transform, hero: Hero, pose: &Pose) {
    draw_hero_cached(pm, base, hero, pose, &mut ArtCache::default());
}

pub(super) fn draw_hero_cached(
    pm: &mut PixmapMut,
    base: Transform,
    hero: Hero,
    pose: &Pose,
    cache: &mut ArtCache,
) {
    let mut pen = Pen { pm };
    let lk = look(hero);

    if hero == Hero::Dog {
        draw_dog_tail(&mut pen, base, pose);
    }
    draw_hero_body(&mut pen, base, hero, &lk, pose);
    pen.glow(
        base,
        (HEAD_CX, HEAD_CY + 54.0 + pose.head_dy + 4.0),
        (66.0, 15.0),
        0x2A1408,
        0.26,
    );
    if hero == Hero::Dog {
        draw_bandana(&mut pen, base, pose);
    }
    let head_ts = rot(
        at(base, HEAD_CX, HEAD_CY + pose.head_dy),
        pose.roll,
        0.0,
        48.0,
    );
    draw_head(&mut pen, head_ts, hero, pose);
    blend_over(pen.pm, cache.keyboard(base));
    draw_lit_keys(&mut pen, base, pose);
    draw_hero_arms(&mut pen, base, hero, &lk, pose);
    let fx_species = match hero {
        Hero::Dog => Species::Dog,
        Hero::Panda => Species::Panda,
        Hero::Duck => Species::Duck,
        Hero::Pig => Species::Pig,
    };
    draw_fx(&mut pen, base, fx_species, pose);
}

fn draw_hero_body(pen: &mut Pen, base: Transform, hero: Hero, lk: &Look, pose: &Pose) {
    let sy = 1.0 + pose.breath * 0.022 + pose.bounce * 0.035;
    let sx = 1.0 - pose.breath * 0.009 - pose.bounce * 0.02;
    let ts = base
        .pre_concat(Transform::from_translate(HEAD_CX, 312.0))
        .pre_concat(Transform::from_scale(sx, sy))
        .pre_concat(Transform::from_translate(-HEAD_CX, -312.0));
    let (rx, ry) = match hero {
        Hero::Duck => (80.0, 70.0),
        Hero::Pig | Hero::Panda => (96.0, 78.0),
        Hero::Dog => (88.0, 72.0),
    };
    let body = ellipse(140.0, 272.0, rx, ry);
    pen.shape_vol(
        &body,
        ts,
        lk.body,
        hex(lk.outline),
        2.5,
        (140.0, 272.0),
        (rx, ry),
    );
    if hero == Hero::Panda {
        // Black shoulders that run down into the black arms.
        for x in [98.0f32, 182.0] {
            let sh = ellipse(x, 238.0, 40.0, 32.0);
            pen.volume(&sh, ts, 0x2E2E34, (x, 236.0), (44.0, 36.0));
        }
    }
    let bib = if hero == Hero::Duck {
        tufted(140.0, 292.0, 46.0, 38.0, 10, 0.10)
    } else {
        ellipse(140.0, 292.0, 52.0, 40.0)
    };
    pen.fill_radial(
        &bib,
        ts,
        (140.0, 292.0),
        (52.0, 40.0),
        LIGHT,
        &[
            (0.0, hex(mix(lk.belly, 0xFFFFFF, 0.4))),
            (1.0, hex(lk.belly)),
        ],
    );
}

fn draw_hero_arms(pen: &mut Pen, base: Transform, hero: Hero, lk: &Look, pose: &Pose) {
    let shoulders = [(96.0f32, 228.0f32), (184.0, 228.0)];
    for paw in pose.paws {
        if paw.y > KB_Y - 20.0 {
            let a = (0.26 + 0.14 * paw.press) * (1.0 - pose.cover);
            pen.glow(
                base,
                (paw.x + 3.0, paw.y + 10.0 + paw.press * 2.0),
                (17.0, 6.5),
                0x0C0E14,
                a,
            );
        }
    }
    let lift = pose.sleep * 4.0;
    let pos = |i: usize| {
        let p = pose.paws[i];
        (p.x, p.y + p.press * 3.0 - lift)
    };
    for (i, sh) in shoulders.iter().enumerate() {
        let (px, py) = pos(i);
        let arm = quad(
            sh.0,
            sh.1,
            (sh.0 + px) / 2.0,
            (sh.1 + py) / 2.0 - 4.0,
            px,
            py - 2.0,
        );
        let width = if hero == Hero::Duck { 21.0 } else { 23.5 };
        pen.stroke(&arm, hex(lk.outline), width + 4.5, base);
        pen.stroke(&arm, hex(lk.arm), width, base);
        pen.stroke(&arm, hexa(0xFFFFFF, 0.14), 8.0, at(base, -4.0, -2.0));
    }
    for i in 0..2 {
        let (px, py) = pos(i);
        let ol = hex(lk.outline);
        match hero {
            Hero::Duck => {
                // Wing tips with three feathers.
                let sx = if i == 0 { -1.0 } else { 1.0 };
                let wing = build(|p| {
                    p.move_to(px - 13.0, py - 6.0);
                    p.quad_to(px, py - 14.0, px + 13.0, py - 6.0);
                    p.quad_to(px + 15.0, py + 4.0, px + 8.0 * sx + 2.0, py + 10.0);
                    p.quad_to(px, py + 13.0, px - 8.0 * sx - 2.0, py + 10.0);
                    p.quad_to(px - 15.0, py + 4.0, px - 13.0, py - 6.0);
                    p.close();
                });
                pen.shape_vol(&wing, base, lk.paw, ol, 2.2, (px, py), (15.0, 12.0));
                for dx in [-5.0f32, 0.0, 5.0] {
                    pen.stroke(
                        &quad(
                            px + dx,
                            py + 1.0,
                            px + dx * 1.2,
                            py + 6.0,
                            px + dx * 1.4,
                            py + 9.0,
                        ),
                        hexa(0xC98A12, 0.8),
                        1.4,
                        base,
                    );
                }
            }
            Hero::Pig => {
                let hoof = ellipse(px, py, 14.5, 11.5);
                pen.shape_vol(&hoof, base, lk.paw, ol, 2.2, (px, py), (14.5, 11.5));
                pen.fill(&ellipse(px, py + 6.0, 9.0, 4.0), hex(0xE58E9E), base);
                pen.stroke(
                    &line(px, py + 2.5, px, py + 9.5),
                    hexa(lk.outline, 0.7),
                    1.6,
                    base,
                );
            }
            Hero::Panda => {
                let paw = ellipse(px, py, 16.0, 12.0);
                pen.shape_vol(&paw, base, lk.paw, ol, 2.0, (px, py), (16.0, 12.0));
                pen.fill(&ellipse(px, py + 4.5, 6.0, 3.6), hexa(0x6A6A75, 0.9), base);
                for dx in [-7.0f32, 0.0, 7.0] {
                    pen.fill(
                        &ellipse(px + dx, py - 1.0, 2.0, 1.8),
                        hexa(0x6A6A75, 0.9),
                        base,
                    );
                }
            }
            Hero::Dog => {
                let paw = ellipse(px, py, 15.0, 11.5);
                pen.shape_vol(&paw, base, lk.paw, ol, 2.2, (px, py), (15.0, 11.5));
                for dx in [-4.5f32, 0.0, 4.5] {
                    pen.stroke(
                        &line(px + dx, py + 3.0, px + dx, py + 8.0),
                        hexa(lk.outline, 0.6),
                        1.4,
                        base,
                    );
                }
            }
        }
    }
}

/// Round glossy eye used by the new heroes.
#[allow(clippy::too_many_arguments)]
fn dot_eye(
    pen: &mut Pen,
    ts: Transform,
    cx: f32,
    cy: f32,
    e: Eyes,
    rx: f32,
    ry: f32,
    lid_fur: u32,
) {
    let dark = hex(0x1E1612);
    if e.happy {
        pen.stroke(
            &quad(cx - rx, cy + 3.0, cx, cy - ry * 0.8, cx + rx, cy + 3.0),
            dark,
            2.9,
            ts,
        );
        return;
    }
    if e.open < 0.2 {
        pen.stroke(&quad(cx - rx, cy, cx, cy + 4.5, cx + rx, cy), dark, 2.7, ts);
        return;
    }
    let ry = ry * e.open;
    // Big glossy eyes: warm light glows up from the bottom of the iris,
    // a large highlight sits top-left and small sparkles around it.
    let eye = ellipse(cx, cy, rx, ry);
    pen.fill_radial(
        &eye,
        ts,
        (cx, cy),
        (rx, ry),
        (0.0, 0.7),
        &[
            (0.0, hex(0x9A6A48)),
            (0.55, hex(0x3A2418)),
            (1.0, hex(0x0E0806)),
        ],
    );
    let lx = e.look.0 * rx * 0.22;
    let ly = e.look.1 * ry * 0.18;
    pen.glow(
        ts,
        (cx + lx, cy + ry * 0.45 + ly),
        (rx * 0.6, ry * 0.3),
        0xFFD9A8,
        0.35,
    );
    let k = 1.0 + e.surprise * 0.3;
    let hx = cx + lx - rx * 0.32;
    let hy = cy + ly - ry * 0.36;
    pen.fill(
        &ellipse(hx, hy, rx * 0.42 * k, ry * 0.36 * k),
        hex(0xFFFFFF),
        ts,
    );
    pen.fill(
        &ellipse(
            cx + lx + rx * 0.38,
            cy + ly + ry * 0.34,
            rx * 0.17,
            rx * 0.17,
        ),
        hexa(0xFFFFFF, 0.9),
        ts,
    );
    pen.fill(
        &ellipse(cx + lx + rx * 0.08, cy + ly - ry * 0.6, rx * 0.1, rx * 0.1),
        hexa(0xFFFFFF, 0.7),
        ts,
    );
    draw_lid(pen, ts, cx, cy, rx, ry, e.lid * 0.55, lid_fur, dark);
}

fn blush(pen: &mut Pen, ts: Transform, x: f32, y: f32, pose: &Pose, rgb: u32) {
    for sx in [-1.0f32, 1.0] {
        pen.glow(ts, (sx * x, y), (13.0, 8.0), rgb, 0.32 + pose.happy * 0.4);
        // A tiny shine on each cheek.
        pen.fill(
            &ellipse(sx * x - 4.0, y - 2.5, 2.2, 1.4),
            hexa(0xFFFFFF, 0.55),
            ts,
        );
    }
}

/// Soft studio light on a round head: a broad highlight on top and a gentle
/// shade under the chin.
fn head_light(pen: &mut Pen, ts: Transform, r: (f32, f32)) {
    pen.glow(
        ts,
        (-r.0 * 0.28, -r.1 * 0.62),
        (r.0 * 0.42, r.1 * 0.2),
        0xFFFFFF,
        0.38,
    );
    pen.glow(
        ts,
        (0.0, r.1 * 0.78),
        (r.0 * 0.7, r.1 * 0.2),
        0x3A1E10,
        0.14,
    );
}

// --- Sirko, a grey Ukrainian yard dog with floppy ears and a bandana ------

fn draw_dog_tail(pen: &mut Pen, base: Transform, pose: &Pose) {
    let wag = (pose.wave * 3.0).sin() * (8.0 + pose.happy * 14.0);
    let ts = rot(base, wag - 10.0, 206.0, 280.0);
    let tail = quad(204.0, 282.0, 236.0, 270.0, 238.0, 236.0);
    pen.stroke(&tail, hex(0x3F3A36), 17.0, ts);
    pen.stroke(&tail, hex(0x9C958D), 12.5, ts);
    pen.fill(&ellipse(238.0, 238.0, 6.0, 6.0), hex(0xEDE6DC), ts);
}

fn draw_bandana(pen: &mut Pen, base: Transform, pose: &Pose) {
    let ts = at(base, 0.0, pose.head_dy * 0.5);
    let scarf = build(|p| {
        p.move_to(HEAD_CX - 46.0, 206.0);
        p.quad_to(HEAD_CX, 218.0, HEAD_CX + 46.0, 206.0);
        p.line_to(HEAD_CX + 8.0, 244.0);
        p.quad_to(HEAD_CX, 250.0, HEAD_CX - 8.0, 244.0);
        p.close();
    });
    pen.stroke(&scarf, hex(0x1F4E9C), 5.0, ts);
    pen.fill_radial(
        &scarf,
        ts,
        (HEAD_CX, 222.0),
        (46.0, 30.0),
        LIGHT,
        &[(0.0, hex(0xFFE77A)), (1.0, hex(0xF5BE12))],
    );
    for (x, y) in [(-22.0, 216.0), (0.0, 224.0), (22.0, 216.0), (0.0, 238.0)] {
        pen.fill(&ellipse(HEAD_CX + x, y, 2.4, 2.4), hex(0x2C6FD1), ts);
    }
}

fn dog_head(pen: &mut Pen, ts: Transform, pose: &Pose) {
    let (fur, dark, light, ol) = (0xA9A29A, 0x5E5751, 0xEDE6DC, hex(0x3F3A36));
    let head = ellipse(0.0, 0.0, 64.0, 56.0);
    let cheeks = tufted(0.0, 14.0, 66.0, 40.0, 12, 0.08);
    pen.silhouette_vol(
        &[(&head, ts), (&cheeks, ts)],
        fur,
        ol,
        2.6,
        (0.0, 0.0),
        (78.0, 68.0),
    );
    head_light(pen, ts, (64.0, 56.0));
    // A darker patch around one eye.
    pen.glow(ts, (27.0, -8.0), (20.0, 18.0), dark, 0.55);
    // Muzzle and nose.
    let muzzle = ellipse(0.0, 24.0, 31.0, 22.0);
    pen.fill_radial(
        &muzzle,
        ts,
        (0.0, 24.0),
        (31.0, 22.0),
        LIGHT,
        &[(0.0, hex(0xFFFFFF)), (1.0, hex(light))],
    );
    pen.stroke(&line(0.0, 20.0, 0.0, 28.0), hex(0x3A2A24), 2.0, ts);
    let nose = build(|p| {
        p.move_to(-10.0, 9.0);
        p.quad_to(0.0, 4.0, 10.0, 9.0);
        p.quad_to(9.0, 18.0, 0.0, 20.0);
        p.quad_to(-9.0, 18.0, -10.0, 9.0);
        p.close();
    });
    pen.fill_radial(
        &nose,
        ts,
        (0.0, 12.0),
        (11.0, 9.0),
        (-0.3, -0.6),
        &[(0.0, hex(0x5A4C46)), (1.0, hex(0x15100E))],
    );
    pen.fill(&ellipse(-3.5, 9.5, 3.0, 1.6), hexa(0xFFFFFF, 0.55), ts);
    if pose.happy > 0.45 {
        // Tongue out, the happiest dog face there is.
        let tongue = build(|p| {
            p.move_to(-7.0, 30.0);
            p.quad_to(-8.0, 44.0, 0.0, 45.0);
            p.quad_to(8.0, 44.0, 7.0, 30.0);
            p.close();
        });
        pen.stroke(&tongue, hex(0xA4344C), 2.0, ts);
        pen.fill_radial(
            &tongue,
            ts,
            (0.0, 36.0),
            (8.0, 9.0),
            LIGHT,
            &[(0.0, hex(0xFF9DAE)), (1.0, hex(0xE85A75))],
        );
        pen.stroke(&line(0.0, 33.0, 0.0, 41.0), hexa(0xB83A55, 0.7), 1.1, ts);
    }
    draw_mouth(pen, ts, pose, 28.0, 12.0, 0x3A2A24, 2.0);
    blush(pen, ts, 44.0, 18.0, pose, 0xE8705A);
    let e = eyes_of(pose);
    for sx in [-1.0f32, 1.0] {
        let ets = scale_at(ts, 1.0 + 0.3 * pose.surprise, sx * 27.0, -8.0);
        dot_eye(pen, ets, sx * 27.0, -8.0, e, 9.0, 11.0, fur);
    }
    draw_brows(pen, ts, pose, (27.0, -23.0), 0x3F3A36, 2.8);
    // Floppy ears hang over the sides of the head.
    let droop = pose.worry * 10.0 + pose.tired * 6.0 - pose.happy * 6.0;
    for (i, sx) in [-1.0f32, 1.0].into_iter().enumerate() {
        let ets = rot(ts, sx * (droop + pose.ears[i]), sx * 46.0, -40.0);
        let ear = build(|p| {
            p.move_to(sx * 34.0, -48.0);
            p.cubic_to(sx * 66.0, -60.0, sx * 84.0, -24.0, sx * 76.0, 14.0);
            p.quad_to(sx * 68.0, 30.0, sx * 58.0, 14.0);
            p.cubic_to(sx * 52.0, -6.0, sx * 46.0, -26.0, sx * 34.0, -48.0);
            p.close();
        });
        pen.shape_vol(&ear, ets, dark, ol, 2.2, (sx * 62.0, -16.0), (26.0, 40.0));
    }
    draw_sweat(pen, ts, 62.0, -34.0, pose.sweat);
}

// --- Leia, a panda with a bamboo sprig ------------------------------------

fn panda_head(pen: &mut Pen, ts: Transform, pose: &Pose) {
    let (white, black, ol) = (0xF4F1EA, 0x2E2E34, hex(0x26262B));
    for (i, sx) in [-1.0f32, 1.0].into_iter().enumerate() {
        let ets = rot(ts, sx * pose.ears[i] * 0.6, sx * 50.0, -44.0);
        pen.shape_vol(
            &ellipse(sx * 50.0, -46.0, 17.0, 16.0),
            ets,
            black,
            ol,
            2.0,
            (sx * 50.0, -46.0),
            (17.0, 16.0),
        );
    }
    // Bamboo sprig tucked behind the right ear.
    let bts = rot(ts, 18.0, 58.0, -58.0);
    pen.stroke(&line(46.0, -40.0, 70.0, -82.0), hex(0x3E7A2A), 6.0, bts);
    pen.stroke(&line(46.0, -40.0, 70.0, -82.0), hex(0x8BC34A), 3.6, bts);
    pen.stroke(&line(53.0, -53.0, 59.0, -53.0), hex(0x3E7A2A), 1.4, bts);
    pen.stroke(&line(62.0, -68.0, 68.0, -68.0), hex(0x3E7A2A), 1.4, bts);
    for (x0, y0, x1, y1) in [(68.0, -78.0, 88.0, -86.0), (66.0, -72.0, 82.0, -64.0)] {
        let leaf = build(|p| {
            p.move_to(x0, y0);
            p.quad_to((x0 + x1) / 2.0, y0 - 8.0, x1, y1);
            p.quad_to((x0 + x1) / 2.0, y1 + 6.0, x0, y0);
            p.close();
        });
        pen.shape(&leaf, hex(0x7CC04B), hex(0x2F6B1E), 1.0, bts);
    }

    let head = ellipse(0.0, 2.0, 70.0, 57.0);
    pen.shape_vol(&head, ts, white, ol, 2.6, (0.0, 0.0), (84.0, 70.0));
    head_light(pen, ts, (70.0, 57.0));
    // Droopy black eye patches.
    let e = eyes_of(pose);
    for sx in [-1.0f32, 1.0] {
        let pts = rot(ts, sx * -28.0, sx * 27.0, -4.0);
        let patch = ellipse(sx * 27.0, -2.0, 15.0, 20.0);
        pen.volume(&patch, pts, black, (sx * 27.0, -2.0), (15.0, 20.0));
        let ets = scale_at(ts, 1.0 + 0.3 * pose.surprise, sx * 27.0, -6.0);
        // A light ring makes the eye read on the black patch.
        if e.open >= 0.2 && !e.happy {
            pen.fill(
                &ellipse(sx * 27.0, -6.0, 8.8, 9.8 * e.open),
                hex(0x5C5C66),
                ets,
            );
        }
        dot_eye_on_dark(pen, ets, sx * 27.0, -6.0, e);
    }
    draw_brows(pen, ts, pose, (27.0, -28.0), 0x2E2E34, 2.8);
    let muzzle = ellipse(0.0, 26.0, 26.0, 18.0);
    pen.fill_radial(
        &muzzle,
        ts,
        (0.0, 26.0),
        (26.0, 18.0),
        LIGHT,
        &[(0.0, hex(0xFFFFFF)), (1.0, hex(0xE8E3D8))],
    );
    let nose = ellipse(0.0, 16.0, 9.0, 6.0);
    pen.fill_radial(
        &nose,
        ts,
        (0.0, 16.0),
        (9.0, 6.0),
        (-0.3, -0.6),
        &[(0.0, hex(0x5A5A64)), (1.0, hex(0x141418))],
    );
    pen.fill(&ellipse(-3.0, 14.0, 2.6, 1.3), hexa(0xFFFFFF, 0.55), ts);
    pen.stroke(&line(0.0, 22.0, 0.0, 27.0), hex(0x2E2E34), 2.0, ts);
    draw_mouth(pen, ts, pose, 27.0, 10.0, 0x2E2E34, 2.0);
    blush(pen, ts, 48.0, 20.0, pose, 0xF07A8A);
    draw_sweat(pen, ts, 66.0, -26.0, pose.sweat);
}

/// Eye on a black patch: the closed and happy arcs are light.
fn dot_eye_on_dark(pen: &mut Pen, ts: Transform, cx: f32, cy: f32, e: Eyes) {
    let light = hex(0xF4F1EA);
    if e.happy {
        pen.stroke(
            &quad(cx - 7.0, cy + 3.0, cx, cy - 6.0, cx + 7.0, cy + 3.0),
            light,
            2.9,
            ts,
        );
        return;
    }
    if e.open < 0.2 {
        pen.stroke(
            &quad(cx - 7.0, cy, cx, cy + 4.5, cx + 7.0, cy),
            light,
            2.7,
            ts,
        );
        return;
    }
    dot_eye(pen, ts, cx, cy, e, 8.0, 9.6, 0x2E2E34);
}

// --- Sonia, a duckling with a cornflower ----------------------------------

fn duck_head(pen: &mut Pen, ts: Transform, pose: &Pose) {
    let (fur, ol) = (0xFFD84A, hex(0x8A5A10));
    // A tuft of three feathers on top.
    let fluff = pose.wave.sin() * pose.happy * 6.0;
    for (i, (x, ang)) in [(-8.0f32, -24.0f32), (0.0, 0.0), (8.0, 24.0)]
        .into_iter()
        .enumerate()
    {
        let fts = rot(ts, ang + fluff * if i == 1 { 0.0 } else { 1.0 }, x, -52.0);
        let feather = build(|p| {
            p.move_to(x - 5.0, -50.0);
            p.quad_to(x - 6.0, -66.0, x + 2.0, -74.0);
            p.quad_to(x + 6.0, -62.0, x + 5.0, -50.0);
            p.close();
        });
        pen.shape_vol(&feather, fts, 0xFFCC33, ol, 1.8, (x, -62.0), (8.0, 14.0));
    }
    let head = ellipse(0.0, 0.0, 64.0, 58.0);
    pen.shape_vol(&head, ts, fur, ol, 2.6, (0.0, 0.0), (78.0, 70.0));
    head_light(pen, ts, (64.0, 58.0));
    blush(pen, ts, 44.0, 16.0, pose, 0xFF8A5A);
    let e = eyes_of(pose);
    for sx in [-1.0f32, 1.0] {
        let ets = scale_at(ts, 1.0 + 0.3 * pose.surprise, sx * 27.0, -10.0);
        dot_eye(pen, ets, sx * 27.0, -10.0, e, 8.8, 10.8, fur);
    }
    draw_brows(pen, ts, pose, (27.0, -25.0), 0x8A5A10, 2.6);

    // A wide flat bill that opens when happy or startled.
    let open = (pose.happy * 6.0).max(pose.surprise * 7.0);
    let lower = rrect(-22.0, 16.0 + open * 0.6, 44.0, 14.0, 7.0);
    let upper = build(|p| {
        p.move_to(-26.0, 14.0);
        p.cubic_to(-26.0, 2.0, 26.0, 2.0, 26.0, 14.0);
        p.cubic_to(26.0, 24.0, -26.0, 24.0, -26.0, 14.0);
        p.close();
    });
    let beak_ol = hex(0xA8520E);
    if open > 1.0 {
        pen.fill(
            &ellipse(0.0, 22.0 + open * 0.3, 16.0, 4.0 + open * 0.6),
            hex(0x8E2E2E),
            ts,
        );
    }
    pen.stroke(&lower, beak_ol, 3.6, ts);
    pen.volume(&lower, ts, 0xF38A1E, (0.0, 22.0), (24.0, 10.0));
    pen.stroke(&upper, beak_ol, 3.6, ts);
    pen.fill_radial(
        &upper,
        ts,
        (0.0, 13.0),
        (27.0, 11.0),
        (-0.3, -0.6),
        &[(0.0, hex(0xFFC15C)), (1.0, hex(0xFF8F1F))],
    );
    for sx in [-1.0f32, 1.0] {
        pen.fill(&ellipse(sx * 6.0, 9.0, 1.8, 1.1), hexa(0xA8520E, 0.8), ts);
    }
    pen.fill(&ellipse(-10.0, 8.0, 6.0, 2.0), hexa(0xFFFFFF, 0.45), ts);

    // A cornflower (волошка) on the side of the head.
    let cts = at(ts, -44.0, -36.0);
    for k in 0..8 {
        let a = k as f32 * 45.0;
        let pts = rot(cts, a, 0.0, 0.0);
        let petal = build(|p| {
            p.move_to(0.0, 0.0);
            p.line_to(-3.2, -9.0);
            p.line_to(-1.0, -7.4);
            p.line_to(0.0, -10.0);
            p.line_to(1.0, -7.4);
            p.line_to(3.2, -9.0);
            p.close();
        });
        pen.shape(&petal, hex(0x3D7BE0), hex(0x1C3F8A), 0.7, pts);
    }
    pen.fill(&ellipse(0.0, 0.0, 3.2, 3.2), hex(0x23308C), cts);
    draw_sweat(pen, ts, 60.0, -28.0, pose.sweat);
}

// --- Mila, a piglet with a flower wreath (віночок) -------------------------

fn pig_head(pen: &mut Pen, ts: Transform, pose: &Pose) {
    let (fur, ol) = (0xF7B5C0, hex(0x8E3F52));
    // Ears with tips folding forward.
    let droop = pose.worry * 12.0 + pose.tired * 6.0 - pose.happy * 4.0;
    for (i, sx) in [-1.0f32, 1.0].into_iter().enumerate() {
        let ets = rot(ts, sx * (droop + pose.ears[i]), sx * 44.0, -40.0);
        let ear = tri((sx * 26.0, -48.0), (sx * 70.0, -70.0), (sx * 60.0, -22.0));
        pen.shape_vol(&ear, ets, fur, ol, 2.2, (sx * 54.0, -46.0), (24.0, 24.0));
        pen.fill(
            &tri((sx * 36.0, -46.0), (sx * 62.0, -60.0), (sx * 56.0, -32.0)),
            hex(0xEF8FA2),
            ets,
        );
    }
    let head = ellipse(0.0, 2.0, 68.0, 56.0);
    pen.shape_vol(&head, ts, fur, ol, 2.6, (0.0, 0.0), (82.0, 68.0));
    head_light(pen, ts, (68.0, 56.0));
    blush(pen, ts, 46.0, 18.0, pose, 0xF0506A);

    // Flower wreath across the top of the head.
    let flowers = [
        (-46.0f32, -32.0f32, 0xE53935u32),
        (-28.0, -46.0, 0xFFC107),
        (-8.0, -53.0, 0x1E88E5),
        (12.0, -53.0, 0xE53935),
        (31.0, -45.0, 0xFFC107),
        (48.0, -31.0, 0x1E88E5),
    ];
    for (i, (x, y, _)) in flowers.iter().enumerate() {
        let a = if i % 2 == 0 { -30.0 } else { 30.0 };
        let lts = rot(ts, a, *x, *y);
        let leaf = ellipse(x + 7.0, *y, 7.0, 3.4);
        pen.shape(&leaf, hex(0x66B23F), hex(0x2F6B1E), 0.9, lts);
    }
    for (x, y, c) in flowers {
        for k in 0..5 {
            let a = k as f32 * std::f32::consts::TAU / 5.0;
            let (px, py) = (x + a.cos() * 4.6, y + a.sin() * 4.6);
            pen.shape(
                &ellipse(px, py, 4.0, 4.0),
                hex(c),
                hex(mix(c, 0x000000, 0.35)),
                0.8,
                ts,
            );
        }
        pen.fill(&ellipse(x, y, 2.6, 2.6), hex(0xFFF3C4), ts);
    }

    let e = eyes_of(pose);
    for sx in [-1.0f32, 1.0] {
        let ets = scale_at(ts, 1.0 + 0.3 * pose.surprise, sx * 28.0, -10.0);
        dot_eye(pen, ets, sx * 28.0, -10.0, e, 8.6, 10.4, fur);
    }
    draw_brows(pen, ts, pose, (28.0, -25.0), 0x8E3F52, 2.6);
    // The snout.
    let snout = ellipse(0.0, 18.0, 23.0, 15.0);
    pen.stroke(&snout, ol, 4.0, ts);
    pen.fill_radial(
        &snout,
        ts,
        (0.0, 18.0),
        (23.0, 15.0),
        (-0.3, -0.6),
        &[(0.0, hex(0xFFC8D2)), (1.0, hex(0xEE8FA1))],
    );
    for sx in [-1.0f32, 1.0] {
        pen.fill(&ellipse(sx * 7.5, 19.0, 3.4, 5.2), hex(0x9C3E55), ts);
    }
    pen.fill(&ellipse(-9.0, 9.5, 6.0, 2.0), hexa(0xFFFFFF, 0.5), ts);
    draw_mouth(pen, ts, pose, 36.0, 10.0, 0x8E3F52, 2.0);
    draw_sweat(pen, ts, 64.0, -28.0, pose.sweat);
}
