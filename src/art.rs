//! All artwork is drawn from vector paths at run time with `tiny-skia`:
//! no sprite sheets, no image files, a few KB of code instead of megabytes of
//! frames, and crisp output at any DPI. Coordinates are "logical pixels" of a
//! `CANVAS_W x CANVAS_H` canvas; the caller supplies the scale transform.

use crate::pet::*;
use tiny_skia::{
    Color, FillRule, LineCap, LineJoin, Paint, Path, PathBuilder, PixmapMut, Rect, Stroke,
    Transform,
};

#[derive(Clone, Copy, Debug)]
pub struct ArtOptions {
    /// Tangerine on the capybara's head.
    pub tangerine: bool,
}

// ---------------------------------------------------------------------------
// Small drawing toolkit
// ---------------------------------------------------------------------------

fn hex(rgb: u32) -> Color {
    hexa(rgb, 1.0)
}

fn hexa(rgb: u32, alpha: f32) -> Color {
    Color::from_rgba8(
        (rgb >> 16) as u8,
        (rgb >> 8) as u8,
        rgb as u8,
        (alpha.clamp(0.0, 1.0) * 255.0).round() as u8,
    )
}

fn mix(a: u32, b: u32, t: f32) -> u32 {
    let t = t.clamp(0.0, 1.0);
    let ch = |s: u32| {
        let x = ((a >> s) & 255) as f32;
        let y = ((b >> s) & 255) as f32;
        ((x + (y - x) * t).round() as u32) & 255
    };
    (ch(16) << 16) | (ch(8) << 8) | ch(0)
}

fn build(f: impl FnOnce(&mut PathBuilder)) -> Path {
    let mut pb = PathBuilder::new();
    f(&mut pb);
    pb.finish().expect("art path must not be empty")
}

fn ellipse(cx: f32, cy: f32, rx: f32, ry: f32) -> Path {
    let rect = Rect::from_xywh(cx - rx, cy - ry, (rx * 2.0).max(0.02), (ry * 2.0).max(0.02))
        .expect("ellipse rect");
    PathBuilder::from_oval(rect).expect("ellipse path")
}

fn rrect(x: f32, y: f32, w: f32, h: f32, r: f32) -> Path {
    let r = r.min(w / 2.0).min(h / 2.0);
    let k = 0.552_284_8 * r;
    build(|p| {
        p.move_to(x + r, y);
        p.line_to(x + w - r, y);
        p.cubic_to(x + w - r + k, y, x + w, y + r - k, x + w, y + r);
        p.line_to(x + w, y + h - r);
        p.cubic_to(x + w, y + h - r + k, x + w - r + k, y + h, x + w - r, y + h);
        p.line_to(x + r, y + h);
        p.cubic_to(x + r - k, y + h, x, y + h - r + k, x, y + h - r);
        p.line_to(x, y + r);
        p.cubic_to(x, y + r - k, x + r - k, y, x + r, y);
        p.close();
    })
}

fn line(x0: f32, y0: f32, x1: f32, y1: f32) -> Path {
    build(|p| {
        p.move_to(x0, y0);
        p.line_to(x1, y1);
    })
}

fn quad(x0: f32, y0: f32, cx: f32, cy: f32, x1: f32, y1: f32) -> Path {
    build(|p| {
        p.move_to(x0, y0);
        p.quad_to(cx, cy, x1, y1);
    })
}

fn tri(a: (f32, f32), b: (f32, f32), c: (f32, f32)) -> Path {
    build(|p| {
        p.move_to(a.0, a.1);
        p.line_to(b.0, b.1);
        p.line_to(c.0, c.1);
        p.close();
    })
}

fn at(ts: Transform, dx: f32, dy: f32) -> Transform {
    ts.pre_concat(Transform::from_translate(dx, dy))
}

fn scale_at(ts: Transform, k: f32, cx: f32, cy: f32) -> Transform {
    ts.pre_concat(Transform::from_translate(cx, cy))
        .pre_concat(Transform::from_scale(k, k))
        .pre_concat(Transform::from_translate(-cx, -cy))
}

fn rot(ts: Transform, deg: f32, cx: f32, cy: f32) -> Transform {
    ts.pre_concat(Transform::from_rotate_at(deg, cx, cy))
}

struct Pen<'a, 'b> {
    pm: &'a mut PixmapMut<'b>,
}

impl Pen<'_, '_> {
    fn fill(&mut self, path: &Path, color: Color, ts: Transform) {
        let mut paint = Paint::default();
        paint.set_color(color);
        paint.anti_alias = true;
        self.pm.fill_path(path, &paint, FillRule::Winding, ts, None);
    }

    fn stroke(&mut self, path: &Path, color: Color, width: f32, ts: Transform) {
        let mut paint = Paint::default();
        paint.set_color(color);
        paint.anti_alias = true;
        let stroke = Stroke {
            width,
            line_cap: LineCap::Round,
            line_join: LineJoin::Round,
            ..Stroke::default()
        };
        self.pm.stroke_path(path, &paint, &stroke, ts, None);
    }

    /// Filled shape with an outline hugging the outside.
    fn shape(&mut self, path: &Path, fill: Color, outline: Color, ow: f32, ts: Transform) {
        self.stroke(path, outline, ow * 2.0, ts);
        self.fill(path, fill, ts);
    }

    /// Several overlapping parts merged into one outlined silhouette: all
    /// outlines first, then all fills, so inner seams disappear.
    fn silhouette(&mut self, parts: &[(&Path, Transform)], fill: Color, outline: Color, ow: f32) {
        for (p, ts) in parts {
            self.stroke(p, outline, ow * 2.0, *ts);
        }
        for (p, ts) in parts {
            self.fill(p, fill, *ts);
        }
    }
}

struct Palette {
    fur: u32,
    fur_dark: u32,
    light: u32,
    outline: u32,
}

const CAPY: Palette = Palette {
    fur: 0xB98153,
    fur_dark: 0x8F5C37,
    light: 0xD6AB7C,
    outline: 0x4A2E1E,
};

const CAT: Palette = Palette {
    fur: 0xF39A3C,
    fur_dark: 0xD2691A,
    light: 0xFFE6C3,
    outline: 0x6B3412,
};

// ---------------------------------------------------------------------------
// Whole pet
// ---------------------------------------------------------------------------

/// Draws the pet, keyboard and paws. `base` maps logical canvas pixels to
/// device pixels. The caller clears the pixmap first.
pub fn draw_pet(
    pm: &mut PixmapMut,
    base: Transform,
    species: Species,
    pose: &Pose,
    opts: ArtOptions,
) {
    let mut pen = Pen { pm };
    let pal = match species {
        Species::Capybara => &CAPY,
        Species::Cat => &CAT,
    };

    if species == Species::Cat {
        draw_cat_tail(&mut pen, base, pose);
    }
    draw_body(&mut pen, base, species, pal, pose);

    let head_ts = rot(
        at(base, HEAD_CX, HEAD_CY + pose.head_dy),
        pose.roll,
        0.0,
        48.0,
    );
    draw_head_inner(&mut pen, head_ts, species, pose, opts);

    draw_keyboard(&mut pen, base, pose);
    draw_arms_and_paws(&mut pen, base, species, pal, pose);
    draw_fx(&mut pen, base, species, pose);
}

/// Paw prints floating up from Enter or Ctrl+S.
fn draw_fx(pen: &mut Pen, base: Transform, species: Species, pose: &Pose) {
    let color = match species {
        Species::Capybara => 0x6A432C,
        Species::Cat => 0xF0808F,
    };
    for f in pose.fx.iter().filter(|f| f.active) {
        let alpha = (1.0 - f.age).clamp(0.0, 1.0);
        let k = 0.8 + 0.5 * f.age;
        let ts = scale_at(at(base, f.x, f.y - f.age * 30.0), k, 0.0, 0.0);
        let c = hexa(color, alpha);
        let outline = hexa(0xFFFFFF, alpha * 0.9);
        let pad = ellipse(0.0, 3.0, 5.2, 4.2);
        let toes = [(-5.2, -3.0), (-1.9, -5.8), (1.9, -5.8), (5.2, -3.0)];
        pen.stroke(&pad, outline, 2.4, ts);
        for (x, y) in toes {
            pen.stroke(&ellipse(x, y, 1.9, 2.1), outline, 2.4, ts);
        }
        pen.fill(&pad, c, ts);
        for (x, y) in toes {
            pen.fill(&ellipse(x, y, 1.9, 2.1), c, ts);
        }
    }
}

/// Where the typing speed is printed: the left part of the keyboard's lip.
pub fn speed_text_rect() -> (f32, f32, f32, f32) {
    let (x, y) = kb_point(0.0, 1.0);
    (x + 12.0, y + 1.0, 96.0, KB_LIP - 2.0)
}

/// Head only, for the tray icon and the executable icon.
pub fn draw_icon(pm: &mut PixmapMut, size: u32, species: Species, opts: ArtOptions) {
    let sc = size as f32 / 176.0;
    let ts = Transform::from_translate(size as f32 / 2.0, size as f32 * 0.56).pre_scale(sc, sc);
    let mut pen = Pen { pm };
    let pose = Pose {
        happy: 0.0,
        ..Pose::default()
    };
    // A little rounded plate so the icon reads on any taskbar colour.
    let bg = rrect(0.0, 0.0, size as f32, size as f32, size as f32 * 0.22);
    pen.fill(&bg, hex(0xFFF3DE), Transform::identity());
    draw_head_inner(&mut pen, ts, species, &pose, opts);
}

fn draw_body(pen: &mut Pen, base: Transform, species: Species, pal: &Palette, pose: &Pose) {
    let squash = 1.0 + pose.breath * 0.012;
    let ts = base
        .pre_concat(Transform::from_translate(HEAD_CX, 312.0))
        .pre_concat(Transform::from_scale(1.0, squash))
        .pre_concat(Transform::from_translate(-HEAD_CX, -312.0));
    match species {
        Species::Capybara => {
            let body = ellipse(140.0, 268.0, 106.0, 84.0);
            pen.shape(&body, hex(0xA8734A), hex(pal.outline), 2.5, ts);
            pen.fill(&ellipse(110.0, 236.0, 46.0, 18.0), hexa(0xFFFFFF, 0.10), ts);
        }
        Species::Cat => {
            let body = ellipse(140.0, 272.0, 84.0, 70.0);
            pen.shape(&body, hex(pal.fur), hex(pal.outline), 2.5, ts);
            pen.fill(&ellipse(140.0, 288.0, 50.0, 40.0), hex(0xFFE0B5), ts);
            for (x, y) in [(84.0, 246.0), (84.0, 262.0), (196.0, 246.0), (196.0, 262.0)] {
                let dir = if x < 140.0 { 1.0 } else { -1.0 };
                pen.stroke(
                    &line(x, y, x + 14.0 * dir, y + 5.0),
                    hex(pal.fur_dark),
                    5.0,
                    ts,
                );
            }
        }
    }
}

fn draw_cat_tail(pen: &mut Pen, base: Transform, pose: &Pose) {
    let ts = rot(base, pose.tail, 206.0, 292.0);
    let tail = build(|p| {
        p.move_to(206.0, 294.0);
        p.cubic_to(254.0, 304.0, 270.0, 240.0, 244.0, 184.0);
    });
    pen.stroke(&tail, hex(CAT.outline), 24.0, ts);
    pen.stroke(&tail, hex(CAT.fur), 19.0, ts);
    // Darker rings and a cream tip.
    for (x0, y0, x1, y1) in [(252.0, 262.0, 266.0, 254.0), (260.0, 226.0, 272.0, 217.0)] {
        pen.stroke(&line(x0, y0, x1, y1), hexa(CAT.fur_dark, 0.9), 4.0, ts);
    }
    pen.fill(&ellipse(244.0, 186.0, 8.0, 8.0), hex(0xFFE0B5), ts);
}

// ---------------------------------------------------------------------------
// Heads
// ---------------------------------------------------------------------------

fn eye_state(pose: &Pose) -> (f32, bool) {
    let open = 1.0 - pose.blink.max(pose.sleep).max(pose.cover);
    (open.clamp(0.0, 1.0), pose.happy > 0.45 && pose.sleep < 0.5)
}

fn draw_head_inner(pen: &mut Pen, ts: Transform, species: Species, pose: &Pose, opts: ArtOptions) {
    match species {
        Species::Capybara => draw_capybara_head(pen, ts, pose, opts),
        Species::Cat => draw_cat_head(pen, ts, pose),
    }
}

fn draw_capybara_head(pen: &mut Pen, ts: Transform, pose: &Pose, opts: ArtOptions) {
    let pal = &CAPY;
    let ol = hex(pal.outline);

    // Small round ears at the top corners, tilted outwards.
    for (i, sx) in [-1.0f32, 1.0].into_iter().enumerate() {
        let ets = rot(ts, sx * 14.0 + pose.ears[i] * sx, sx * 54.0, -38.0);
        pen.shape(
            &ellipse(sx * 56.0, -44.0, 10.5, 12.0),
            hex(pal.fur_dark),
            ol,
            2.2,
            ets,
        );
        pen.fill(&ellipse(sx * 56.0, -43.0, 5.5, 7.0), hex(0x5B3822), ets);
    }

    // Wide, flat-topped head.
    let head = rrect(-69.0, -49.0, 138.0, 101.0, 36.0);
    pen.shape(&head, hex(pal.fur), ol, 2.6, ts);
    pen.fill(
        &ellipse(0.0, -37.0, 54.0, 13.0),
        hexa(pal.fur_dark, 0.5),
        ts,
    );
    pen.fill(&ellipse(-24.0, -44.0, 26.0, 6.0), hexa(0xFFFFFF, 0.14), ts);

    // The famous blunt capybara muzzle: tall, wide, with a big dark nose.
    let muzzle = rrect(-53.0, -4.0, 106.0, 63.0, 25.0);
    pen.shape(&muzzle, hex(pal.light), hexa(pal.outline, 0.55), 1.4, ts);
    let nose = rrect(-37.0, 0.0, 74.0, 29.0, 13.0);
    pen.fill(&nose, hex(0x6A432C), ts);
    pen.fill(&ellipse(-14.0, 14.0, 4.4, 3.8), hex(0x20120B), ts);
    pen.fill(&ellipse(14.0, 14.0, 4.4, 3.8), hex(0x20120B), ts);
    pen.fill(&ellipse(-17.0, 6.0, 9.0, 2.4), hexa(0xFFFFFF, 0.26), ts);

    // Mouth: calm line, bigger smile when happy.
    let smile = 5.0 + pose.happy * 5.0;
    let mouth = hex(0x5B3A29);
    pen.stroke(&line(0.0, 29.0, 0.0, 37.0), mouth, 2.4, ts);
    pen.stroke(
        &quad(0.0, 37.0, -5.0, 37.0 + smile, -17.0, 39.0),
        mouth,
        2.4,
        ts,
    );
    pen.stroke(
        &quad(0.0, 37.0, 5.0, 37.0 + smile, 17.0, 39.0),
        mouth,
        2.4,
        ts,
    );
    if pose.happy > 0.55 {
        let teeth = rrect(-5.5, 38.5, 11.0, 7.0, 1.8);
        pen.fill(&teeth, hex(0xFFF8EA), ts);
        pen.stroke(&teeth, hexa(pal.outline, 0.6), 1.0, ts);
        pen.stroke(&line(0.0, 38.5, 0.0, 45.5), hexa(pal.outline, 0.5), 0.9, ts);
    }

    // Blush on the cheeks, outside the muzzle.
    let blush = 0.14 + pose.happy * 0.42;
    for sx in [-1.0f32, 1.0] {
        pen.fill(
            &ellipse(sx * 58.0, 6.0, 8.0, 6.0),
            hexa(0xE8705A, blush),
            ts,
        );
    }

    // Small calm eyes, wide apart, with heavy "I am relaxed" lids.
    let (open, happy_eyes) = eye_state(pose);
    for sx in [-1.0f32, 1.0] {
        let ets = scale_at(ts, 1.0 + 0.35 * pose.surprise, sx * 44.0, -21.0);
        draw_eye_capy(pen, ets, sx * 44.0, -21.0, open, happy_eyes, pose.look);
    }

    if opts.tangerine {
        draw_tangerine(pen, at(ts, 0.0, 4.0));
    }
}

fn draw_eye_capy(
    pen: &mut Pen,
    ts: Transform,
    cx: f32,
    cy: f32,
    open: f32,
    happy: bool,
    look: (f32, f32),
) {
    let dark = hex(0x1E1410);
    if happy {
        pen.stroke(
            &quad(cx - 7.0, cy + 3.0, cx, cy - 6.0, cx + 7.0, cy + 3.0),
            dark,
            2.8,
            ts,
        );
    } else if open < 0.2 {
        pen.stroke(
            &quad(cx - 7.0, cy, cx, cy + 4.5, cx + 7.0, cy),
            dark,
            2.6,
            ts,
        );
    } else {
        let (rx, ry) = (6.4, 7.8 * open);
        pen.fill(&ellipse(cx, cy, rx, ry), dark, ts);
        let hx = cx + look.0 * 2.0 - 1.9;
        let hy = cy + look.1 * 1.8 - 2.6 * open;
        pen.fill(
            &ellipse(hx, hy, 2.3, 2.3 * open.max(0.5)),
            hex(0xFFFFFF),
            ts,
        );
        // Heavy lid: covers the top quarter of the eye.
        let lid_bottom = cy - ry * 0.72;
        pen.fill(
            &ellipse(cx, lid_bottom - ry * 0.55, rx + 1.6, ry * 0.55 + 1.0),
            hex(CAPY.fur),
            ts,
        );
        pen.stroke(
            &quad(
                cx - rx,
                lid_bottom + 0.4,
                cx,
                lid_bottom + 1.8,
                cx + rx,
                lid_bottom + 0.4,
            ),
            hexa(CAPY.outline, 0.85),
            1.7,
            ts,
        );
    }
}

fn draw_tangerine(pen: &mut Pen, ts: Transform) {
    let tts = rot(ts, -4.0, 0.0, -58.0);
    let fruit = ellipse(0.0, -61.0, 17.0, 15.0);
    pen.shape(&fruit, hex(0xFF9F1C), hex(0x9C4F0A), 2.0, tts);
    pen.fill(&ellipse(-5.5, -66.0, 6.0, 3.8), hexa(0xFFFFFF, 0.35), tts);
    pen.fill(&ellipse(7.0, -54.0, 9.0, 5.0), hexa(0xC4620B, 0.25), tts);
    pen.stroke(&line(0.0, -75.0, 1.0, -79.0), hex(0x5E3A12), 2.4, tts);
    let leaf = build(|p| {
        p.move_to(1.0, -77.0);
        p.quad_to(8.0, -88.0, 18.0, -80.0);
        p.quad_to(10.0, -73.0, 1.0, -77.0);
        p.close();
    });
    pen.shape(&leaf, hex(0x66B23F), hex(0x2F6B1E), 1.4, tts);
}

fn draw_cat_head(pen: &mut Pen, ts: Transform, pose: &Pose) {
    let pal = &CAT;
    let ol = hex(pal.outline);
    let fur = hex(pal.fur);

    // Ears and head share one outlined silhouette.
    let head = ellipse(0.0, 0.0, 69.0, 58.0);
    let cheeks_l = ellipse(-56.0, 20.0, 18.0, 14.0);
    let cheeks_r = ellipse(56.0, 20.0, 18.0, 14.0);
    let ear_l = tri((-66.0, -14.0), (-61.0, -80.0), (-16.0, -50.0));
    let ear_r = tri((66.0, -14.0), (61.0, -80.0), (16.0, -50.0));
    let ets_l = rot(ts, pose.ears[0], -48.0, -40.0);
    let ets_r = rot(ts, -pose.ears[1], 48.0, -40.0);
    pen.silhouette(
        &[
            (&ear_l, ets_l),
            (&ear_r, ets_r),
            (&head, ts),
            (&cheeks_l, ts),
            (&cheeks_r, ts),
        ],
        fur,
        ol,
        2.6,
    );
    let inner_l = tri((-57.0, -30.0), (-55.0, -66.0), (-28.0, -48.0));
    let inner_r = tri((57.0, -30.0), (55.0, -66.0), (28.0, -48.0));
    pen.fill(&inner_l, hex(0xF8A8A6), ets_l);
    pen.fill(&inner_r, hex(0xF8A8A6), ets_r);
    pen.fill(&ellipse(-18.0, -42.0, 26.0, 9.0), hexa(0xFFFFFF, 0.14), ts);

    // Stripes.
    let st = hex(pal.fur_dark);
    pen.stroke(&line(0.0, -56.0, 0.0, -37.0), st, 5.0, ts);
    pen.stroke(&line(-16.0, -53.0, -13.0, -40.0), st, 4.4, ts);
    pen.stroke(&line(16.0, -53.0, 13.0, -40.0), st, 4.4, ts);
    for sx in [-1.0f32, 1.0] {
        pen.stroke(&line(sx * 69.0, 4.0, sx * 54.0, 9.0), st, 4.0, ts);
        pen.stroke(&line(sx * 69.0, 18.0, sx * 54.0, 18.0), st, 4.0, ts);
    }

    // Muzzle, nose, mouth.
    pen.fill(&ellipse(0.0, 24.0, 28.0, 19.0), hex(pal.light), ts);
    pen.fill(
        &tri((-6.5, 12.0), (6.5, 12.0), (0.0, 20.0)),
        hex(0xF0808F),
        ts,
    );
    pen.stroke(
        &tri((-6.0, 12.5), (6.0, 12.5), (0.0, 19.0)),
        hex(0xF0808F),
        2.0,
        ts,
    );
    let mouth = hex(0x6B3412);
    pen.stroke(&line(0.0, 20.0, 0.0, 25.0), mouth, 2.0, ts);
    pen.stroke(&quad(0.0, 25.0, -4.0, 31.0, -11.0, 28.0), mouth, 2.0, ts);
    pen.stroke(&quad(0.0, 25.0, 4.0, 31.0, 11.0, 28.0), mouth, 2.0, ts);
    if pose.happy > 0.55 {
        let o = ellipse(0.0, 32.0, 6.0, 4.0 + pose.happy * 2.0);
        pen.fill(&o, hex(0x7A2B3A), ts);
        pen.fill(&ellipse(0.0, 34.0, 3.4, 2.0), hex(0xF08A9A), ts);
    }

    // Blush.
    for sx in [-1.0f32, 1.0] {
        pen.fill(
            &ellipse(sx * 47.0, 17.0, 9.0, 5.5),
            hexa(0xF0505A, 0.12 + pose.happy * 0.4),
            ts,
        );
    }

    // Big eyes with slit pupils.
    let (open, happy_eyes) = eye_state(pose);
    for sx in [-1.0f32, 1.0] {
        let ets = scale_at(ts, 1.0 + 0.25 * pose.surprise, sx * 28.0, -6.0);
        draw_eye_cat(pen, ets, sx * 28.0, -6.0, open, happy_eyes, pose.look);
    }

    // Whiskers.
    let wh = hexa(pal.outline, 0.55);
    for sx in [-1.0f32, 1.0] {
        for (dy_out, dy_in) in [(-9.0f32, 20.0f32), (1.0, 25.0), (11.0, 29.0)] {
            pen.stroke(
                &quad(
                    sx * 38.0,
                    dy_in,
                    sx * 58.0,
                    dy_in + dy_out * 0.3,
                    sx * 80.0,
                    dy_in + dy_out,
                ),
                wh,
                1.4,
                ts,
            );
        }
    }
}

fn draw_eye_cat(
    pen: &mut Pen,
    ts: Transform,
    cx: f32,
    cy: f32,
    open: f32,
    happy: bool,
    look: (f32, f32),
) {
    let dark = hex(0x3A2210);
    if happy {
        pen.stroke(
            &quad(cx - 9.0, cy + 4.0, cx, cy - 7.0, cx + 9.0, cy + 4.0),
            dark,
            3.0,
            ts,
        );
    } else if open < 0.2 {
        pen.stroke(
            &quad(cx - 9.0, cy, cx, cy + 5.0, cx + 9.0, cy),
            dark,
            2.8,
            ts,
        );
    } else {
        let ry = 13.0 * open;
        let iris = ellipse(cx, cy, 11.0, ry);
        pen.shape(&iris, hex(0x9BDB5C), dark, 1.6, ts);
        pen.fill(
            &ellipse(cx, cy - ry * 0.45, 9.0, ry * 0.4),
            hexa(0x4E9A2E, 0.35),
            ts,
        );
        let px = cx + look.0 * 3.4;
        let py = cy + look.1 * 3.0;
        pen.fill(&ellipse(px, py, 4.4, ry * 0.8), hex(0x16100A), ts);
        pen.fill(
            &ellipse(px - 3.2, py - ry * 0.4, 3.0, 3.0 * open.max(0.5)),
            hex(0xFFFFFF),
            ts,
        );
        pen.fill(
            &ellipse(px + 3.6, py + ry * 0.38, 1.5, 1.5),
            hexa(0xFFFFFF, 0.8),
            ts,
        );
    }
}

// ---------------------------------------------------------------------------
// Keyboard, arms and paws
// ---------------------------------------------------------------------------

fn poly(points: &[(f32, f32)]) -> Path {
    build(|p| {
        p.move_to(points[0].0, points[0].1);
        for pt in &points[1..] {
            p.line_to(pt.0, pt.1);
        }
        p.close();
    })
}

fn draw_keyboard(pen: &mut Pen, base: Transform, pose: &Pose) {
    // Deck and the front lip form one outlined slab lying on the desk.
    let fl = kb_point(0.0, 0.0);
    let fr = kb_point(1.0, 0.0);
    let nr = kb_point(1.0, 1.0);
    let nl = kb_point(0.0, 1.0);
    let deck = poly(&[fl, fr, nr, nl]);
    let lip = poly(&[
        nl,
        nr,
        (nr.0 - 2.0, nr.1 + KB_LIP),
        (nl.0 + 2.0, nl.1 + KB_LIP),
    ]);
    pen.silhouette(
        &[(&deck, base), (&lip, base)],
        hex(0x3E4452),
        hex(0x1B1E25),
        1.8,
    );
    pen.fill(&lip, hex(0x2A2E38), base);
    // Soft highlight along the far edge of the deck.
    let hl = poly(&[fl, fr, kb_point(0.97, 0.06), kb_point(0.03, 0.06)]);
    pen.fill(&hl, hexa(0xFFFFFF, 0.10), base);
    // A tiny Ukrainian flag badge on the lip.
    let fx = nr.0 - 26.0;
    let fy = nr.1 + (KB_LIP - 4.8) / 2.0;
    pen.fill(&rrect(fx, fy, 12.0, 2.4, 0.6), hex(0x0057B7), base);
    pen.fill(&rrect(fx, fy + 2.4, 12.0, 2.4, 0.6), hex(0xFFD700), base);

    let glow_of = |row: u8, col: u8| {
        pose.lit
            .iter()
            .filter(|l| l.glow > 0.0 && l.row == row && l.col == col)
            .fold(0.0f32, |a, l| a.max(l.glow))
    };

    for (row, widths) in KB_ROWS.iter().enumerate() {
        for col in 0..widths.len() {
            let cell = KeyCell {
                row: row as u8,
                col: col as u8,
            };
            let (u0, v0, u1, v1) = cell.uv_rect();
            let (gu, gv) = (0.0065, 0.04);
            let corners = [
                kb_point(u0 + gu, v0 + gv),
                kb_point(u1 - gu, v0 + gv),
                kb_point(u1 - gu, v1 - gv),
                kb_point(u0 + gu, v1 - gv),
            ];
            let g = glow_of(row as u8, col as u8);
            let modifier = widths[col] > 1.0 || row == 4;
            let enter = row == 2 && col == widths.len() - 1;
            let top = if enter {
                0xA9BEDF
            } else if modifier {
                0xC3C8D3
            } else {
                0xE6E9F0
            };
            let top = mix(top, 0xFFD25A, g);
            let side = mix(0x8A91A2, 0xC99A1E, g);
            // Key side facing the viewer, then the key top. A pressed key
            // sinks, so less of its side shows.
            let lift = 2.0 - g * 1.2;
            let sides: Vec<(f32, f32)> = corners.iter().map(|&(x, y)| (x, y + 0.6)).collect();
            let tops: Vec<(f32, f32)> = corners.iter().map(|&(x, y)| (x, y - lift + 0.6)).collect();
            let side_path = poly(&sides);
            let top_path = poly(&tops);
            pen.stroke(&side_path, hex(side), 1.4, base);
            pen.fill(&side_path, hex(side), base);
            pen.stroke(&top_path, hex(top), 1.2, base);
            pen.fill(&top_path, hex(top), base);
        }
    }
}

fn draw_arms_and_paws(
    pen: &mut Pen,
    base: Transform,
    species: Species,
    pal: &Palette,
    pose: &Pose,
) {
    let shoulders = [(96.0f32, 228.0f32), (184.0, 228.0)];
    let (fur, ol) = match species {
        Species::Capybara => (0xA8734A, pal.outline),
        Species::Cat => (pal.fur, pal.outline),
    };
    let sleep_lift = pose.sleep * 4.0;
    for i in 0..2 {
        let paw = pose.paws[i];
        let (px, py) = (paw.x, paw.y + paw.press * 3.0 - sleep_lift);
        let arm = quad(
            shoulders[i].0,
            shoulders[i].1,
            (shoulders[i].0 + px) / 2.0,
            (shoulders[i].1 + py) / 2.0 - 4.0,
            px,
            py - 2.0,
        );
        pen.stroke(&arm, hex(ol), 28.0, base);
        pen.stroke(&arm, hex(fur), 23.5, base);
    }
    for i in 0..2 {
        let paw = pose.paws[i];
        let (px, py) = (paw.x, paw.y + paw.press * 3.0 - sleep_lift);
        match species {
            Species::Capybara => {
                let shape = ellipse(px, py, 16.0, 12.0);
                pen.shape(&shape, hex(0xA8734A), hex(pal.outline), 2.2, base);
                for dx in [-5.0f32, 0.0, 5.0] {
                    pen.stroke(
                        &line(px + dx, py + 3.0, px + dx, py + 8.0),
                        hexa(pal.outline, 0.7),
                        1.5,
                        base,
                    );
                }
            }
            Species::Cat => {
                let shape = ellipse(px, py, 14.5, 11.5);
                pen.shape(&shape, hex(0xFFE9CC), hex(pal.outline), 2.2, base);
                for dx in [-4.5f32, 0.0, 4.5] {
                    pen.stroke(
                        &line(px + dx, py + 3.0, px + dx, py + 8.0),
                        hexa(pal.outline, 0.6),
                        1.4,
                        base,
                    );
                }
            }
        }
    }
}

// ---------------------------------------------------------------------------
// Speech bubble (the text itself is drawn by the platform layer)
// ---------------------------------------------------------------------------

/// Where the speech bubble tail points (just above the head).
pub fn bubble_tip(species: Species) -> (f32, f32) {
    match species {
        Species::Capybara => (HEAD_CX - 24.0, 84.0),
        Species::Cat => (HEAD_CX, 84.0),
    }
}

/// Bubble body in logical canvas coordinates. `tip` is where the tail points.
pub fn draw_bubble(
    pm: &mut PixmapMut,
    base: Transform,
    rect: (f32, f32, f32, f32),
    tip: (f32, f32),
) {
    let (x, y, w, h) = rect;
    let mut pen = Pen { pm };
    let body = rrect(x, y, w, h, 12.0);
    let tx = tip.0.clamp(x + 18.0, x + w - 18.0);
    let tail = tri((tx - 8.0, y + h - 2.0), (tx + 8.0, y + h - 2.0), tip);
    pen.silhouette(
        &[(&body, base), (&tail, base)],
        hex(0xFFFDF6),
        hex(0x5B4636),
        1.6,
    );
}

#[cfg(test)]
mod tests {
    use super::*;
    use tiny_skia::Pixmap;

    fn render(species: Species, pose: &Pose) -> Pixmap {
        let mut pm = Pixmap::new(280, 316).unwrap();
        draw_pet(
            &mut pm.as_mut(),
            Transform::identity(),
            species,
            pose,
            ArtOptions { tangerine: true },
        );
        pm
    }

    #[test]
    fn draws_something_for_every_species() {
        for species in [Species::Capybara, Species::Cat] {
            let pm = render(species, &Pose::default());
            let opaque = pm.pixels().iter().filter(|p| p.alpha() > 0).count();
            assert!(opaque > 20_000, "{species:?}: {opaque} pixels");
            // The top-left corner stays transparent so clicks pass through.
            assert_eq!(pm.pixel(2, 2).unwrap().alpha(), 0);
        }
    }

    #[test]
    fn extreme_poses_do_not_panic() {
        let mut pose = Pose::default();
        pose.blink = 1.0;
        pose.sleep = 1.0;
        pose.happy = 1.0;
        pose.look = (1.0, 1.0);
        pose.tail = 30.0;
        pose.ears = [14.0, -14.0];
        for species in [Species::Capybara, Species::Cat] {
            render(species, &pose);
        }
    }

    #[test]
    fn icon_renders() {
        for species in [Species::Capybara, Species::Cat] {
            let mut pm = Pixmap::new(32, 32).unwrap();
            draw_icon(
                &mut pm.as_mut(),
                32,
                species,
                ArtOptions { tangerine: true },
            );
            assert!(pm.pixels().iter().any(|p| p.alpha() == 255));
        }
    }
}
