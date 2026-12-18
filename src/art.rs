//! All artwork is drawn from vector paths at run time with `tiny-skia`:
//! no sprite sheets, no image files, a few KB of code instead of megabytes of
//! frames, and crisp output at any DPI. Coordinates are "logical pixels" of a
//! `CANVAS_W x CANVAS_H` canvas; the caller supplies the scale transform.

use crate::pet::*;
use tiny_skia::{
    Color, FillRule, GradientStop, LineCap, LineJoin, Paint, Path, PathBuilder, Pixmap, PixmapMut,
    Point, PremultipliedColorU8, RadialGradient, Rect, SpreadMode, Stroke, Transform,
};

#[path = "art_heroes.rs"]
pub mod heroes;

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

/// Light comes from the upper left: the bright spot of every rounded shape,
/// as a fraction of its radii.
const LIGHT: (f32, f32) = (-0.38, -0.52);

impl Pen<'_, '_> {
    fn paint_fill(&mut self, path: &Path, paint: &Paint, ts: Transform) {
        self.pm.fill_path(path, paint, FillRule::Winding, ts, None);
    }

    fn fill(&mut self, path: &Path, color: Color, ts: Transform) {
        let mut paint = Paint::default();
        paint.set_color(color);
        paint.anti_alias = true;
        self.paint_fill(path, &paint, ts);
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

    /// Fills `path` with an elliptical radial gradient centred at `c` with
    /// radii `r` (local coordinates). `focal` is where the first stop sits,
    /// as a fraction of the radii.
    fn fill_radial(
        &mut self,
        path: &Path,
        ts: Transform,
        c: (f32, f32),
        r: (f32, f32),
        focal: (f32, f32),
        stops: &[(f32, Color)],
    ) {
        let stops = stops
            .iter()
            .map(|&(p, col)| GradientStop::new(p, col))
            .collect();
        // A plain radial gradient centred on the bright spot is several
        // times cheaper to rasterize than a focal (two-point) one, and
        // reads the same: the lit side gets the light stops, the far side
        // the dark ones.
        let reach = 1.0 + (focal.0 * focal.0 + focal.1 * focal.1).sqrt() * 0.6;
        let shader = RadialGradient::new(
            Point::from_xy(focal.0, focal.1),
            Point::from_xy(focal.0, focal.1),
            reach,
            stops,
            SpreadMode::Pad,
            Transform::from_row(r.0.max(0.01), 0.0, 0.0, r.1.max(0.01), c.0, c.1),
        );
        let Some(shader) = shader else {
            return;
        };
        let paint = Paint {
            shader,
            anti_alias: true,
            ..Paint::default()
        };
        self.paint_fill(path, &paint, ts);
    }

    /// Rounded fur, skin or fruit: bright towards the light, base colour in
    /// the middle, darker at the far edge.
    fn volume(&mut self, path: &Path, ts: Transform, base: u32, c: (f32, f32), r: (f32, f32)) {
        self.fill_radial(
            path,
            ts,
            c,
            r,
            LIGHT,
            &[
                (0.0, hex(mix(base, 0xFFFFFF, 0.27))),
                (1.0, hex(mix(base, 0x2A1408, 0.20))),
            ],
        );
    }

    /// A soft spot that fades to nothing at its edge: shadows, blush, glow.
    fn glow(&mut self, ts: Transform, c: (f32, f32), r: (f32, f32), rgb: u32, alpha: f32) {
        if alpha <= 0.003 {
            return;
        }
        let path = ellipse(c.0, c.1, r.0, r.1);
        self.fill_radial(
            &path,
            ts,
            c,
            r,
            (0.0, 0.0),
            &[(0.0, hexa(rgb, alpha)), (1.0, hexa(rgb, 0.0))],
        );
    }

    /// Filled shape with an outline hugging the outside.
    fn shape(&mut self, path: &Path, fill: Color, outline: Color, ow: f32, ts: Transform) {
        self.stroke(path, outline, ow * 2.0, ts);
        self.fill(path, fill, ts);
    }

    /// Outlined shape with volume shading.
    #[allow(clippy::too_many_arguments)]
    fn shape_vol(
        &mut self,
        path: &Path,
        ts: Transform,
        base: u32,
        outline: Color,
        ow: f32,
        c: (f32, f32),
        r: (f32, f32),
    ) {
        self.stroke(path, outline, ow * 2.0, ts);
        self.volume(path, ts, base, c, r);
    }

    /// Several overlapping parts merged into one outlined silhouette with
    /// shared volume shading: all outlines first, then all fills, so inner
    /// seams disappear.
    fn silhouette_vol(
        &mut self,
        parts: &[(&Path, Transform)],
        base: u32,
        outline: Color,
        ow: f32,
        c: (f32, f32),
        r: (f32, f32),
    ) {
        for (p, ts) in parts {
            self.stroke(p, outline, ow * 2.0, *ts);
        }
        for (p, ts) in parts {
            self.volume(p, *ts, base, c, r);
        }
    }

    /// Flat-coloured silhouette (keyboard, bubble).
    fn silhouette(&mut self, parts: &[(&Path, Transform)], fill: Color, outline: Color, ow: f32) {
        for (p, ts) in parts {
            self.stroke(p, outline, ow * 2.0, *ts);
        }
        for (p, ts) in parts {
            self.fill(p, fill, *ts);
        }
    }
}

/// An ellipse whose outline is made of little fur tufts pointing outwards.
fn tufted(cx: f32, cy: f32, rx: f32, ry: f32, n: usize, depth: f32) -> Path {
    let pt = |a: f32, k: f32| (cx + a.cos() * rx * k, cy + a.sin() * ry * k);
    let da = std::f32::consts::TAU / n as f32;
    build(|p| {
        let s = pt(0.0, 1.0 - depth * 0.4);
        p.move_to(s.0, s.1);
        for i in 0..n {
            let a = i as f32 * da;
            let c1 = pt(a + da * 0.30, 1.0 + depth * 0.2);
            let tip = pt(a + da * 0.62, 1.0 + depth);
            let c2 = pt(a + da * 0.80, 1.0);
            let next = pt(a + da, 1.0 - depth * 0.4);
            p.quad_to(c1.0, c1.1, tip.0, tip.1);
            p.quad_to(c2.0, c2.1, next.0, next.1);
        }
        p.close();
    })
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

/// Capybara body and arm colour (a touch darker than the head).
const CAPY_BODY: u32 = 0xA8734A;

// ---------------------------------------------------------------------------
// Whole pet
// ---------------------------------------------------------------------------

/// Layers that look the same in every frame, drawn once per scale. The
/// keyboard with its 60 keys is the most expensive part of a frame, and only
/// the few glowing keys change.
#[derive(Default)]
pub struct ArtCache {
    keyboard: Option<Layer>,
}

struct Layer {
    base: Transform,
    x0: i32,
    y0: i32,
    pm: Pixmap,
}

impl ArtCache {
    fn keyboard(&mut self, base: Transform) -> &Layer {
        if self.keyboard.as_ref().is_some_and(|l| l.base != base) {
            self.keyboard = None;
        }
        self.keyboard.get_or_insert_with(|| {
            // Logical bounds of the keyboard, its outline and the shadow.
            let (l, _) = kb_point(0.0, 1.0);
            let (r, _) = kb_point(1.0, 1.0);
            let mut pts = [
                Point::from_xy(l - 4.0, KB_Y - 12.0),
                Point::from_xy(r + 4.0, KB_Y + KB_D + KB_LIP + 4.0),
            ];
            base.map_points(&mut pts);
            let x0 = pts[0].x.floor() as i32;
            let y0 = pts[0].y.floor() as i32;
            let w = (pts[1].x.ceil() as i32 - x0).max(1) as u32;
            let h = (pts[1].y.ceil() as i32 - y0).max(1) as u32;
            let mut pm = Pixmap::new(w, h).expect("keyboard layer");
            let ts = base.post_translate(-x0 as f32, -y0 as f32);
            draw_keyboard_static(
                &mut Pen {
                    pm: &mut pm.as_mut(),
                },
                ts,
            );
            Layer { base, x0, y0, pm }
        })
    }
}

/// Source-over of a pre-rendered layer at a whole-pixel offset. Much
/// cheaper than drawing it through a transformed pattern.
fn blend_over(dst: &mut PixmapMut, layer: &Layer) {
    let (dw, dh) = (dst.width() as i32, dst.height() as i32);
    let sw = layer.pm.width() as i32;
    let src = layer.pm.pixels();
    let out = dst.pixels_mut();
    for (sy, row) in src.chunks_exact(sw as usize).enumerate() {
        let dy = layer.y0 + sy as i32;
        if !(0..dh).contains(&dy) {
            continue;
        }
        for (sx, s) in row.iter().enumerate() {
            let dx = layer.x0 + sx as i32;
            let a = s.alpha();
            if a == 0 || !(0..dw).contains(&dx) {
                continue;
            }
            let d = &mut out[(dy * dw + dx) as usize];
            if a == 255 {
                *d = *s;
                continue;
            }
            let inv = 255 - a as u32;
            let f = |sc: u8, dc: u8| (sc as u32 + (dc as u32 * inv + 127) / 255).min(255) as u8;
            let alpha = f(a, d.alpha());
            *d = PremultipliedColorU8::from_rgba(
                f(s.red(), d.red()).min(alpha),
                f(s.green(), d.green()).min(alpha),
                f(s.blue(), d.blue()).min(alpha),
                alpha,
            )
            .unwrap_or(*s);
        }
    }
}

/// Draws the pet, keyboard and paws. `base` maps logical canvas pixels to
/// device pixels. The caller clears the pixmap first.
pub fn draw_pet(
    pm: &mut PixmapMut,
    base: Transform,
    species: Species,
    pose: &Pose,
    opts: ArtOptions,
) {
    draw_pet_cached(pm, base, species, pose, opts, &mut ArtCache::default());
}

/// Same as [`draw_pet`], reusing layers from `cache` between frames.
pub fn draw_pet_cached(
    pm: &mut PixmapMut,
    base: Transform,
    species: Species,
    pose: &Pose,
    opts: ArtOptions,
    cache: &mut ArtCache,
) {
    if let Some(hero) = heroes::Hero::of(species) {
        heroes::draw_hero_cached(pm, base, hero, pose, cache);
        return;
    }
    let mut pen = Pen { pm };
    let pal = match species {
        Species::Capybara => &CAPY,
        _ => &CAT,
    };

    if species == Species::Cat {
        draw_cat_tail(&mut pen, base, pose);
    }
    draw_body(&mut pen, base, species, pal, pose);

    // The head casts a soft shadow onto the chest.
    let chin = match species {
        Species::Capybara => 50.0,
        _ => 54.0,
    };
    pen.glow(
        base,
        (HEAD_CX, HEAD_CY + chin + pose.head_dy + 4.0),
        (66.0, 15.0),
        0x2A1408,
        0.30,
    );

    let head_ts = rot(
        at(base, HEAD_CX, HEAD_CY + pose.head_dy),
        pose.roll,
        0.0,
        48.0,
    );
    draw_head_inner(&mut pen, head_ts, species, pose, opts);

    blend_over(pen.pm, cache.keyboard(base));
    draw_lit_keys(&mut pen, base, pose);
    draw_arms_and_paws(&mut pen, base, species, pal, pose);
    draw_fx(&mut pen, base, species, pose);
}

fn heart_path() -> Path {
    build(|p| {
        p.move_to(0.0, 6.0);
        p.cubic_to(-9.0, -0.5, -7.5, -8.5, -3.6, -8.0);
        p.cubic_to(-1.6, -7.8, -0.4, -6.4, 0.0, -4.8);
        p.cubic_to(0.4, -6.4, 1.6, -7.8, 3.6, -8.0);
        p.cubic_to(7.5, -8.5, 9.0, -0.5, 0.0, 6.0);
        p.close();
    })
}

fn star_path(r: f32) -> Path {
    let pts: Vec<(f32, f32)> = (0..10)
        .map(|i| {
            let a = -std::f32::consts::FRAC_PI_2 + i as f32 * std::f32::consts::PI / 5.0;
            let k = if i % 2 == 0 { r } else { r * 0.46 };
            (a.cos() * k, a.sin() * k)
        })
        .collect();
    poly(&pts)
}

/// Particles: paw prints from Enter, hearts from a click, stars from a
/// record or Ctrl+S, and "Z" while sleeping.
fn draw_fx(pen: &mut Pen, base: Transform, species: Species, pose: &Pose) {
    for f in pose.fx.iter().filter(|f| f.active) {
        let age = f.age.clamp(0.0, 1.0);
        // Fade out over the last 40% of the life; pop in quickly.
        let alpha = ((1.0 - age) / 0.4).min(1.0) * (age / 0.08).min(1.0);
        let ease = 1.0 - (1.0 - age) * (1.0 - age);
        match f.kind {
            FxKind::Paw => {
                let color = match species {
                    Species::Capybara => 0x6A432C,
                    Species::Dog | Species::Panda => 0x4A4A55,
                    _ => 0xF0808F,
                };
                let k = 0.8 + 0.5 * age;
                let ts = scale_at(at(base, f.x, f.y - age * 30.0), k, 0.0, 0.0);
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
            FxKind::Heart => {
                let x = f.x + f.drift * ease + (age * 9.0).sin() * 3.0;
                let k = 0.7 + 0.7 * ease;
                let ts = scale_at(at(base, x, f.y - ease * 46.0), k, 0.0, 0.0);
                let heart = heart_path();
                pen.stroke(&heart, hexa(0xFFFFFF, alpha * 0.95), 3.0, ts);
                pen.fill_radial(
                    &heart,
                    ts,
                    (0.0, -1.0),
                    (9.0, 8.0),
                    LIGHT,
                    &[(0.0, hexa(0xFF9DB0, alpha)), (1.0, hexa(0xE8385A, alpha))],
                );
            }
            FxKind::Star => {
                let x = f.x + f.drift * ease;
                let k = 0.6 + 0.8 * ease;
                let ts = rot(
                    scale_at(at(base, x, f.y - ease * 38.0), k, 0.0, 0.0),
                    age * 160.0,
                    0.0,
                    0.0,
                );
                let star = star_path(8.0);
                pen.stroke(&star, hexa(0xFFFFFF, alpha * 0.95), 3.0, ts);
                pen.fill_radial(
                    &star,
                    ts,
                    (0.0, 0.0),
                    (8.0, 8.0),
                    (0.0, 0.0),
                    &[(0.0, hexa(0xFFF3A8, alpha)), (1.0, hexa(0xF5A916, alpha))],
                );
            }
            FxKind::Zzz => {
                let x = f.x + age * 16.0 + (age * 6.0).sin() * 3.0;
                let k = 0.55 + 0.75 * age;
                let ts = rot(
                    scale_at(at(base, x, f.y - age * 34.0), k, 0.0, 0.0),
                    -12.0,
                    0.0,
                    0.0,
                );
                let z = build(|p| {
                    p.move_to(-5.0, -5.5);
                    p.line_to(5.0, -5.5);
                    p.line_to(-5.0, 5.5);
                    p.line_to(5.0, 5.5);
                });
                pen.stroke(&z, hexa(0xFFFFFF, alpha * 0.9), 5.2, ts);
                pen.stroke(&z, hexa(0x5D6FA3, alpha), 2.6, ts);
            }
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
    // Breathing and the springy bounce squash and stretch the body around
    // the bottom edge, keeping its volume roughly constant.
    let sy = 1.0 + pose.breath * 0.022 + pose.bounce * 0.035;
    let sx = 1.0 - pose.breath * 0.009 - pose.bounce * 0.02;
    let ts = base
        .pre_concat(Transform::from_translate(HEAD_CX, 312.0))
        .pre_concat(Transform::from_scale(sx, sy))
        .pre_concat(Transform::from_translate(-HEAD_CX, -312.0));
    match species {
        Species::Capybara => {
            let body = ellipse(140.0, 268.0, 106.0, 84.0);
            pen.shape_vol(
                &body,
                ts,
                CAPY_BODY,
                hex(pal.outline),
                2.5,
                (140.0, 268.0),
                (106.0, 84.0),
            );
            pen.glow(ts, (140.0, 292.0), (62.0, 40.0), 0xC99A6E, 0.45);
            // A few hair strokes on the shoulders.
            for (x, y, dx) in [
                (62.0, 238.0, 6.0),
                (72.0, 226.0, 6.0),
                (218.0, 238.0, -6.0),
                (208.0, 226.0, -6.0),
            ] {
                pen.stroke(
                    &line(x, y, x + dx, y + 7.0),
                    hexa(pal.outline, 0.30),
                    1.6,
                    ts,
                );
            }
        }
        _ => {
            let body = ellipse(140.0, 272.0, 84.0, 70.0);
            pen.shape_vol(
                &body,
                ts,
                pal.fur,
                hex(pal.outline),
                2.5,
                (140.0, 272.0),
                (84.0, 70.0),
            );
            // Fluffy cream chest.
            let bib = tufted(140.0, 290.0, 50.0, 40.0, 11, 0.13);
            pen.fill_radial(
                &bib,
                ts,
                (140.0, 290.0),
                (50.0, 40.0),
                LIGHT,
                &[
                    (0.0, hex(0xFFF6E6)),
                    (0.6, hex(0xFFE0B5)),
                    (1.0, hex(0xF2C48C)),
                ],
            );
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

/// Point on the cat's tail centre line, `s` from 0 (root) to 1 (tip),
/// with a travelling wave on top of the resting curve.
fn tail_point(s: f32, wave: f32) -> (f32, f32) {
    let (p0, p1, p2, p3) = (
        (206.0f32, 294.0f32),
        (254.0, 304.0),
        (270.0, 240.0),
        (240.0, 184.0),
    );
    let u = 1.0 - s;
    let b = |a: f32, b: f32, c: f32, d: f32| {
        u * u * u * a + 3.0 * u * u * s * b + 3.0 * u * s * s * c + s * s * s * d
    };
    let x = b(p0.0, p1.0, p2.0, p3.0);
    let y = b(p0.1, p1.1, p2.1, p3.1);
    (x + (wave - s * 3.2).sin() * 9.0 * s.powf(1.4), y)
}

fn draw_cat_tail(pen: &mut Pen, base: Transform, pose: &Pose) {
    // The canvas ends just right of the tail, so it swings mostly inwards.
    let swing = if pose.tail > 0.0 {
        pose.tail * 0.25
    } else {
        pose.tail
    };
    let ts = rot(base, swing, 206.0, 292.0);
    const N: usize = 16;
    let pts: Vec<(f32, f32)> = (0..=N)
        .map(|i| tail_point(i as f32 / N as f32, pose.wave))
        .collect();
    let tail = build(|p| {
        p.move_to(pts[0].0, pts[0].1);
        for w in pts[1..].windows(2) {
            let mid = ((w[0].0 + w[1].0) / 2.0, (w[0].1 + w[1].1) / 2.0);
            p.quad_to(w[0].0, w[0].1, mid.0, mid.1);
        }
        let last = pts[N];
        p.line_to(last.0, last.1);
    });
    pen.stroke(&tail, hex(CAT.outline), 24.0, ts);
    pen.stroke(&tail, hex(CAT.fur), 19.0, ts);
    // Light along the left side of the tail gives it roundness.
    pen.stroke(&tail, hexa(0xFFFFFF, 0.16), 6.0, at(ts, -4.0, -1.0));
    // Darker rings and a cream tip.
    for s in [0.55f32, 0.75] {
        let (x0, y0) = tail_point(s - 0.03, pose.wave);
        let (x1, y1) = tail_point(s + 0.03, pose.wave);
        let (nx, ny) = (y1 - y0, x0 - x1);
        let len = (nx * nx + ny * ny).sqrt().max(0.01);
        let (nx, ny) = (nx / len * 8.0, ny / len * 8.0);
        let (cx, cy) = tail_point(s, pose.wave);
        pen.stroke(
            &line(cx - nx, cy - ny, cx + nx, cy + ny),
            hexa(CAT.fur_dark, 0.9),
            4.0,
            ts,
        );
    }
    let (tx, ty) = pts[N];
    pen.fill_radial(
        &ellipse(tx, ty + 2.0, 8.5, 8.5),
        ts,
        (tx, ty + 2.0),
        (8.5, 8.5),
        LIGHT,
        &[(0.0, hex(0xFFF6E6)), (1.0, hex(0xF2C48C))],
    );
}

// ---------------------------------------------------------------------------
// Heads
// ---------------------------------------------------------------------------

/// How the eyes look right now.
#[derive(Clone, Copy)]
struct Eyes {
    /// 0 closed .. 1 open.
    open: f32,
    /// Happy "^ ^" arcs.
    happy: bool,
    /// 0..1 upper lid coming down (tired, focused).
    lid: f32,
    look: (f32, f32),
    surprise: f32,
}

fn eyes_of(pose: &Pose) -> Eyes {
    let open = (1.0 - pose.blink.max(pose.sleep).max(pose.cover)).clamp(0.0, 1.0);
    let lid = (pose.tired * 0.75).max(pose.focus * 0.45) * (1.0 - pose.surprise);
    Eyes {
        open,
        happy: pose.happy > 0.45 && pose.sleep < 0.5,
        lid,
        look: pose.look,
        surprise: pose.surprise,
    }
}

/// Eyebrows only show when the face has something to say.
fn draw_brows(pen: &mut Pen, ts: Transform, pose: &Pose, eye: (f32, f32), color: u32, width: f32) {
    let strength = pose
        .focus
        .max(pose.worry)
        .max(pose.surprise)
        .max(pose.tired * 0.8);
    if strength < 0.05 || pose.sleep > 0.5 || pose.cover > 0.5 {
        return;
    }
    // Positive tilt pulls the inner end down (determined), negative lifts
    // it (worried).
    let tilt = pose.focus * 4.5 - pose.worry * 5.5 - pose.tired * 1.5;
    let lift = pose.surprise * 6.0 + pose.worry * 2.0 - pose.focus * 1.0 - pose.tired * 1.0;
    for sx in [-1.0f32, 1.0] {
        let (ex, ey) = (sx * eye.0, eye.1 - lift);
        let inner = (ex - sx * 8.0, ey + tilt);
        let outer = (ex + sx * 8.5, ey - tilt * 0.35);
        let mid = ((inner.0 + outer.0) / 2.0, (inner.1 + outer.1) / 2.0 - 2.5);
        pen.stroke(
            &quad(inner.0, inner.1, mid.0, mid.1, outer.0, outer.1),
            hexa(color, strength.min(1.0)),
            width,
            ts,
        );
    }
}

/// A small blue sweat drop next to the head when typing very fast.
fn draw_sweat(pen: &mut Pen, ts: Transform, at_x: f32, at_y: f32, alpha: f32) {
    if alpha <= 0.0 {
        return;
    }
    let drop = build(|p| {
        p.move_to(at_x, at_y - 9.0);
        p.cubic_to(
            at_x + 2.0,
            at_y - 4.0,
            at_x + 6.0,
            at_y,
            at_x + 6.0,
            at_y + 3.5,
        );
        p.cubic_to(
            at_x + 6.0,
            at_y + 7.5,
            at_x - 6.0,
            at_y + 7.5,
            at_x - 6.0,
            at_y + 3.5,
        );
        p.cubic_to(at_x - 6.0, at_y, at_x - 2.0, at_y - 4.0, at_x, at_y - 9.0);
        p.close();
    });
    pen.stroke(&drop, hexa(0x2F6FB0, alpha * 0.8), 2.4, ts);
    pen.fill_radial(
        &drop,
        ts,
        (at_x, at_y + 2.0),
        (7.0, 9.0),
        LIGHT,
        &[(0.0, hexa(0xE6F6FF, alpha)), (1.0, hexa(0x6CB8F0, alpha))],
    );
}

fn draw_head_inner(pen: &mut Pen, ts: Transform, species: Species, pose: &Pose, opts: ArtOptions) {
    match species {
        Species::Capybara => draw_capybara_head(pen, ts, pose, opts),
        Species::Cat => draw_cat_head(pen, ts, pose),
        other => {
            if let Some(hero) = heroes::Hero::of(other) {
                heroes::draw_head(pen, ts, hero, pose);
            }
        }
    }
}

/// Mouth shared by both pets: what it does depends on the mood.
fn draw_mouth(pen: &mut Pen, ts: Transform, pose: &Pose, y: f32, w: f32, color: u32, width: f32) {
    let c = hex(color);
    if pose.surprise > 0.3 && pose.cover < 0.5 {
        let o = ellipse(
            0.0,
            y + 4.0,
            w * 0.32,
            w * 0.42 * pose.surprise.min(1.0) + 1.0,
        );
        pen.fill(&o, hex(0x5A1E28), ts);
        pen.stroke(&o, c, width * 0.8, ts);
        return;
    }
    if pose.worry > 0.3 {
        let wob = build(|p| {
            p.move_to(-w, y + 2.0);
            p.quad_to(-w * 0.5, y - 1.5, 0.0, y + 2.0);
            p.quad_to(w * 0.5, y + 5.5, w, y + 2.0);
        });
        pen.stroke(&wob, c, width, ts);
        return;
    }
    let smile = 4.0 + pose.happy * 5.0 - pose.tired * 2.0;
    pen.stroke(
        &quad(0.0, y, -w * 0.3, y + smile, -w, y + 2.0),
        c,
        width,
        ts,
    );
    pen.stroke(&quad(0.0, y, w * 0.3, y + smile, w, y + 2.0), c, width, ts);
    if pose.focus > 0.4 && pose.happy < 0.5 {
        // Concentration: the tip of the tongue peeks out.
        let tongue = build(|p| {
            p.move_to(-4.0, y + 1.5);
            p.quad_to(-4.5, y + 8.0, 0.0, y + 8.0);
            p.quad_to(4.5, y + 8.0, 4.0, y + 1.5);
            p.close();
        });
        pen.stroke(&tongue, c, width * 0.7, ts);
        pen.fill_radial(
            &tongue,
            ts,
            (0.0, y + 4.0),
            (5.0, 5.0),
            LIGHT,
            &[(0.0, hex(0xFFB3BE)), (1.0, hex(0xE46A80))],
        );
        pen.stroke(
            &line(0.0, y + 3.0, 0.0, y + 5.5),
            hexa(0xC24A60, 0.7),
            1.0,
            ts,
        );
    }
}

fn draw_capybara_head(pen: &mut Pen, ts: Transform, pose: &Pose, opts: ArtOptions) {
    let pal = &CAPY;
    let ol = hex(pal.outline);

    // Small round ears at the top corners, tilted outwards. They wiggle when
    // happy and droop when worried or tired.
    let wiggle = pose.happy * 10.0 * (pose.wave * 4.0).sin();
    let droop = pose.worry * 16.0 + pose.tired * 8.0 + pose.surprise * -6.0;
    for (i, sx) in [-1.0f32, 1.0].into_iter().enumerate() {
        let ang = sx * (14.0 + droop) + pose.ears[i] * sx + wiggle;
        let ets = rot(ts, ang, sx * 54.0, -38.0);
        pen.shape_vol(
            &ellipse(sx * 56.0, -44.0, 10.5, 12.0),
            ets,
            pal.fur_dark,
            ol,
            2.2,
            (sx * 56.0, -44.0),
            (10.5, 12.0),
        );
        pen.fill(&ellipse(sx * 56.0, -43.0, 5.5, 7.0), hex(0x5B3822), ets);
    }

    // A little tuft of hair, off to the side so the tangerine does not hide it.
    for (x0, y0, cx, cy, x1, y1) in [
        (-38.0, -47.0, -41.0, -52.0, -45.0, -54.0),
        (-32.0, -48.0, -32.0, -54.0, -29.0, -58.0),
        (-26.0, -48.0, -24.0, -52.0, -19.0, -53.0),
    ] {
        let hair = quad(x0, y0, cx, cy, x1, y1);
        pen.stroke(&hair, ol, 6.4, ts);
        pen.stroke(&hair, hex(pal.fur), 3.6, ts);
    }

    // Wide, flat-topped head.
    let head = rrect(-69.0, -49.0, 138.0, 101.0, 36.0);
    pen.shape_vol(&head, ts, pal.fur, ol, 2.6, (0.0, -2.0), (82.0, 66.0));
    pen.glow(ts, (0.0, -37.0), (56.0, 13.0), pal.fur_dark, 0.35);
    pen.glow(ts, (-26.0, -40.0), (24.0, 7.0), 0xFFFFFF, 0.20);
    // Short hair strokes on the cheeks.
    for sx in [-1.0f32, 1.0] {
        for (y, len) in [(-4.0f32, 6.0f32), (6.0, 7.0), (16.0, 6.0)] {
            pen.stroke(
                &line(sx * 64.0, y, sx * (64.0 - len), y + 2.5),
                hexa(pal.outline, 0.22),
                1.4,
                ts,
            );
        }
    }

    // The famous blunt capybara muzzle: tall, wide, with a big dark nose.
    let muzzle = rrect(-53.0, -4.0, 106.0, 63.0, 25.0);
    pen.stroke(&muzzle, hexa(pal.outline, 0.55), 2.8, ts);
    pen.volume(&muzzle, ts, pal.light, (0.0, 26.0), (60.0, 38.0));
    let nose = rrect(-37.0, 0.0, 74.0, 29.0, 13.0);
    pen.fill_radial(
        &nose,
        ts,
        (0.0, 14.0),
        (40.0, 17.0),
        (-0.3, -0.6),
        &[
            (0.0, hex(0x8A5A3C)),
            (0.6, hex(0x6A432C)),
            (1.0, hex(0x4A2C1C)),
        ],
    );
    pen.fill(&ellipse(-14.0, 14.0, 4.4, 3.8), hex(0x20120B), ts);
    pen.fill(&ellipse(14.0, 14.0, 4.4, 3.8), hex(0x20120B), ts);
    pen.fill(&ellipse(-17.0, 6.0, 9.0, 2.4), hexa(0xFFFFFF, 0.30), ts);
    pen.fill(&ellipse(-25.0, 7.5, 2.0, 1.2), hexa(0xFFFFFF, 0.45), ts);

    // Mouth: calm line, bigger smile when happy, other shapes for moods.
    let mouth = 0x5B3A29;
    pen.stroke(&line(0.0, 29.0, 0.0, 37.0), hex(mouth), 2.4, ts);
    draw_mouth(pen, ts, pose, 37.0, 17.0, mouth, 2.4);
    if pose.happy > 0.55 && pose.surprise < 0.3 && pose.worry < 0.3 {
        let teeth = rrect(-5.5, 38.5, 11.0, 7.0, 1.8);
        pen.fill(&teeth, hex(0xFFF8EA), ts);
        pen.stroke(&teeth, hexa(pal.outline, 0.6), 1.0, ts);
        pen.stroke(&line(0.0, 38.5, 0.0, 45.5), hexa(pal.outline, 0.5), 0.9, ts);
    }

    // Soft blush on the cheeks, outside the muzzle.
    let blush = 0.22 + pose.happy * 0.5;
    for sx in [-1.0f32, 1.0] {
        pen.glow(ts, (sx * 58.0, 7.0), (11.0, 8.0), 0xE8605A, blush);
    }

    // Small calm eyes, wide apart, with heavy "I am relaxed" lids.
    let eyes = eyes_of(pose);
    for sx in [-1.0f32, 1.0] {
        let ets = scale_at(ts, 1.0 + 0.35 * pose.surprise, sx * 44.0, -21.0);
        draw_eye_capy(pen, ets, sx * 44.0, -21.0, eyes);
    }
    draw_brows(pen, ts, pose, (44.0, -34.0), pal.outline, 3.0);
    draw_sweat(pen, ts, 66.0, -30.0, pose.sweat);

    if opts.tangerine {
        let tts = rot(at(ts, 0.0, 4.0), pose.fruit, 0.0, -48.0);
        draw_tangerine(pen, tts);
    }
}

/// Upper lid as a patch of fur with a curved edge, `cover` 0..1 of the eye.
#[allow(clippy::too_many_arguments)]
fn draw_lid(
    pen: &mut Pen,
    ts: Transform,
    cx: f32,
    cy: f32,
    rx: f32,
    ry: f32,
    cover: f32,
    fur: u32,
    edge: Color,
) {
    if cover <= 0.01 {
        return;
    }
    let top = cy - ry - 1.5;
    let bottom = cy - ry + 2.0 * ry * cover.min(1.0);
    let lid = build(|p| {
        p.move_to(cx - rx - 2.0, top);
        p.line_to(cx + rx + 2.0, top);
        p.line_to(cx + rx + 2.0, bottom);
        p.quad_to(cx, bottom + 3.2, cx - rx - 2.0, bottom);
        p.close();
    });
    pen.fill(&lid, hex(fur), ts);
    pen.stroke(
        &quad(
            cx - rx,
            bottom + 0.4,
            cx,
            bottom + 2.0,
            cx + rx,
            bottom + 0.4,
        ),
        edge,
        1.8,
        ts,
    );
}

fn draw_eye_capy(pen: &mut Pen, ts: Transform, cx: f32, cy: f32, e: Eyes) {
    let dark = hex(0x1E1410);
    if e.happy {
        pen.stroke(
            &quad(cx - 7.0, cy + 3.0, cx, cy - 6.0, cx + 7.0, cy + 3.0),
            dark,
            2.8,
            ts,
        );
    } else if e.open < 0.2 {
        pen.stroke(
            &quad(cx - 7.0, cy, cx, cy + 4.5, cx + 7.0, cy),
            dark,
            2.6,
            ts,
        );
    } else {
        let (rx, ry) = (6.4, 7.8 * e.open);
        pen.fill_radial(
            &ellipse(cx, cy, rx, ry),
            ts,
            (cx, cy),
            (rx, ry),
            (0.1, 0.55),
            &[
                (0.0, hex(0x5A3A2A)),
                (0.7, hex(0x24170F)),
                (1.0, hex(0x120A06)),
            ],
        );
        let hx = cx + e.look.0 * 2.0 - 1.9;
        let hy = cy + e.look.1 * 1.8 - 2.6 * e.open;
        let k = 1.0 + e.surprise * 0.3;
        pen.fill(
            &ellipse(hx, hy, 2.4 * k, 2.4 * k * e.open.max(0.5)),
            hex(0xFFFFFF),
            ts,
        );
        pen.fill(
            &ellipse(hx + 3.6, hy + 4.2 * e.open, 1.1, 1.1),
            hexa(0xFFFFFF, 0.8),
            ts,
        );
        // Heavy lid: covers the top of the eye, more when tired.
        let cover = 0.10 + 0.55 * e.lid;
        draw_lid(
            pen,
            ts,
            cx,
            cy,
            rx,
            ry,
            cover,
            CAPY.fur,
            hexa(CAPY.outline, 0.85),
        );
    }
}

fn draw_tangerine(pen: &mut Pen, tts: Transform) {
    let tts = rot(tts, -4.0, 0.0, -58.0);
    let fruit = ellipse(0.0, -61.0, 17.0, 15.0);
    pen.stroke(&fruit, hex(0x9C4F0A), 4.0, tts);
    pen.fill_radial(
        &fruit,
        tts,
        (0.0, -61.0),
        (17.0, 15.0),
        LIGHT,
        &[
            (0.0, hex(0xFFC46B)),
            (0.55, hex(0xFF9F1C)),
            (1.0, hex(0xD9700A)),
        ],
    );
    // Dimpled peel.
    for (x, y) in [(-8.0, -58.0), (4.0, -64.0), (9.0, -56.0), (-2.0, -52.0)] {
        pen.fill(&ellipse(x, y, 0.9, 0.9), hexa(0xB85A08, 0.45), tts);
    }
    pen.fill(&ellipse(-6.0, -67.0, 5.5, 3.2), hexa(0xFFFFFF, 0.55), tts);
    pen.stroke(&line(0.0, -75.0, 1.0, -79.0), hex(0x5E3A12), 2.4, tts);
    let leaf = build(|p| {
        p.move_to(1.0, -77.0);
        p.quad_to(8.0, -88.0, 18.0, -80.0);
        p.quad_to(10.0, -73.0, 1.0, -77.0);
        p.close();
    });
    pen.stroke(&leaf, hex(0x2F6B1E), 2.8, tts);
    pen.fill_radial(
        &leaf,
        tts,
        (9.0, -80.0),
        (9.0, 5.0),
        (-0.4, -0.4),
        &[(0.0, hex(0x8BD460)), (1.0, hex(0x4E9A2E))],
    );
    pen.stroke(
        &quad(2.0, -77.0, 9.0, -80.0, 15.0, -80.0),
        hexa(0x2F6B1E, 0.6),
        0.9,
        tts,
    );
}

fn draw_cat_head(pen: &mut Pen, ts: Transform, pose: &Pose) {
    let pal = &CAT;
    let ol = hex(pal.outline);

    // Ears flatten when startled or worried, perk up when happy.
    let flat = pose.surprise * 24.0 + pose.worry * 14.0 + pose.tired * 8.0 - pose.happy * 4.0;
    let ets_l = rot(ts, pose.ears[0] - flat, -48.0, -40.0);
    let ets_r = rot(ts, -pose.ears[1] + flat, 48.0, -40.0);

    // Ears, head and fluffy cheeks share one outlined silhouette.
    let head = ellipse(0.0, 0.0, 69.0, 58.0);
    let cheeks_l = tufted(-56.0, 20.0, 19.0, 15.0, 6, 0.28);
    let cheeks_r = tufted(56.0, 20.0, 19.0, 15.0, 6, 0.28);
    let ear_l = tri((-66.0, -14.0), (-61.0, -80.0), (-16.0, -50.0));
    let ear_r = tri((66.0, -14.0), (61.0, -80.0), (16.0, -50.0));
    pen.silhouette_vol(
        &[
            (&ear_l, ets_l),
            (&ear_r, ets_r),
            (&head, ts),
            (&cheeks_l, ts),
            (&cheeks_r, ts),
        ],
        pal.fur,
        ol,
        2.6,
        (0.0, 0.0),
        (82.0, 70.0),
    );
    let inner_l = tri((-57.0, -30.0), (-55.0, -66.0), (-28.0, -48.0));
    let inner_r = tri((57.0, -30.0), (55.0, -66.0), (28.0, -48.0));
    for (inner, ets, cx) in [(&inner_l, ets_l, -47.0), (&inner_r, ets_r, 47.0)] {
        pen.fill_radial(
            inner,
            ets,
            (cx, -40.0),
            (18.0, 26.0),
            (0.0, 0.0),
            &[(0.0, hex(0xFFC4C2)), (1.0, hex(0xE98987))],
        );
        // Ear fur.
        let sx = cx.signum();
        pen.stroke(
            &quad(sx * 52.0, -34.0, sx * 47.0, -44.0, sx * 50.0, -52.0),
            hexa(0xFFF1E0, 0.85),
            1.6,
            ets,
        );
    }
    pen.glow(ts, (-20.0, -40.0), (26.0, 9.0), 0xFFFFFF, 0.22);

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
    let muzzle = ellipse(0.0, 24.0, 28.0, 19.0);
    pen.fill_radial(
        &muzzle,
        ts,
        (0.0, 24.0),
        (28.0, 19.0),
        LIGHT,
        &[
            (0.0, hex(0xFFF8EC)),
            (0.6, hex(pal.light)),
            (1.0, hex(0xF6D3A4)),
        ],
    );
    let nose = tri((-6.5, 12.0), (6.5, 12.0), (0.0, 20.0));
    pen.stroke(&nose, hex(0xE0707F), 2.0, ts);
    pen.fill(&nose, hex(0xF0808F), ts);
    pen.fill(&ellipse(-1.8, 13.8, 2.2, 1.2), hexa(0xFFFFFF, 0.6), ts);
    let mouth = 0x6B3412;
    pen.stroke(&line(0.0, 20.0, 0.0, 25.0), hex(mouth), 2.0, ts);
    if pose.happy > 0.55 && pose.surprise < 0.3 && pose.worry < 0.3 {
        pen.stroke(
            &quad(0.0, 25.0, -4.0, 31.0, -11.0, 28.0),
            hex(mouth),
            2.0,
            ts,
        );
        pen.stroke(&quad(0.0, 25.0, 4.0, 31.0, 11.0, 28.0), hex(mouth), 2.0, ts);
        let o = ellipse(0.0, 32.0, 6.0, 4.0 + pose.happy * 2.0);
        pen.fill(&o, hex(0x7A2B3A), ts);
        pen.fill(&ellipse(0.0, 34.0, 3.4, 2.0), hex(0xF08A9A), ts);
    } else {
        draw_mouth(pen, ts, pose, 25.0, 11.0, mouth, 2.0);
    }

    // Soft blush.
    for sx in [-1.0f32, 1.0] {
        pen.glow(
            ts,
            (sx * 47.0, 18.0),
            (12.0, 7.5),
            0xF0505A,
            0.22 + pose.happy * 0.45,
        );
    }

    // Big eyes with slit pupils that go round when startled.
    let eyes = eyes_of(pose);
    for sx in [-1.0f32, 1.0] {
        let ets = scale_at(ts, 1.0 + 0.25 * pose.surprise, sx * 28.0, -6.0);
        draw_eye_cat(pen, ets, sx * 28.0, -6.0, eyes);
    }
    draw_brows(pen, ts, pose, (28.0, -25.0), pal.outline, 2.8);
    draw_sweat(pen, ts, 64.0, -24.0, pose.sweat);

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

fn draw_eye_cat(pen: &mut Pen, ts: Transform, cx: f32, cy: f32, e: Eyes) {
    let dark = hex(0x3A2210);
    if e.happy {
        pen.stroke(
            &quad(cx - 9.0, cy + 4.0, cx, cy - 7.0, cx + 9.0, cy + 4.0),
            dark,
            3.0,
            ts,
        );
    } else if e.open < 0.2 {
        pen.stroke(
            &quad(cx - 9.0, cy, cx, cy + 5.0, cx + 9.0, cy),
            dark,
            2.8,
            ts,
        );
    } else {
        let ry = 13.0 * e.open;
        let iris = ellipse(cx, cy, 11.0, ry);
        pen.stroke(&iris, dark, 3.2, ts);
        // Light enters from the top and glows out of the bottom of the iris.
        pen.fill_radial(
            &iris,
            ts,
            (cx, cy),
            (11.0, ry),
            (0.0, 0.6),
            &[
                (0.0, hex(0xE4FFA8)),
                (0.45, hex(0x9BDB5C)),
                (1.0, hex(0x4E9A2E)),
            ],
        );
        pen.glow(ts, (cx, cy - ry * 0.6), (10.0, ry * 0.45), 0x2F6B1E, 0.35);
        let px = cx + e.look.0 * 3.4;
        let py = cy + e.look.1 * 3.0;
        let pw = 4.2 + e.surprise * 4.5;
        let ph = ry * (0.8 - e.surprise * 0.2);
        pen.fill(&ellipse(px, py, pw, ph), hex(0x16100A), ts);
        pen.fill(
            &ellipse(px - 3.2, py - ry * 0.4, 3.2, 3.2 * e.open.max(0.5)),
            hex(0xFFFFFF),
            ts,
        );
        pen.fill(
            &ellipse(px + 3.6, py + ry * 0.38, 1.5, 1.5),
            hexa(0xFFFFFF, 0.8),
            ts,
        );
        draw_lid(pen, ts, cx, cy, 11.0, ry, e.lid * 0.55, CAT.fur, dark);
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

fn draw_keyboard_static(pen: &mut Pen, base: Transform) {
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

    for (row, widths) in KB_ROWS.iter().enumerate() {
        for col in 0..widths.len() {
            draw_key(pen, base, row, col, 0.0);
        }
    }
}

/// Keys that were just pressed glow on top of the cached keyboard.
fn draw_lit_keys(pen: &mut Pen, base: Transform, pose: &Pose) {
    for (i, l) in pose.lit.iter().enumerate() {
        if l.glow <= 0.0 {
            continue;
        }
        // The same key lit twice: draw it once, with the brighter glow.
        let same = |o: &LitKey| o.row == l.row && o.col == l.col && o.glow > 0.0;
        if pose.lit[..i].iter().any(same) {
            continue;
        }
        let g = pose
            .lit
            .iter()
            .filter(|o| same(o))
            .fold(0.0f32, |a, o| a.max(o.glow));
        let (row, col) = (l.row as usize, l.col as usize);
        if row < KB_ROWS.len() && col < KB_ROWS[row].len() {
            draw_key(pen, base, row, col, g);
        }
    }
    // The pet's body shades the far edge of the keyboard.
    pen.glow(base, (HEAD_CX, KB_Y + 2.0), (100.0, 10.0), 0x10131A, 0.30);
}

/// One key cap: the side facing the viewer, then the top. `g` is the glow
/// of a key that was just pressed. A lit key covers exactly the same pixels
/// as the unlit one, so it can be drawn over the cached keyboard.
fn draw_key(pen: &mut Pen, base: Transform, row: usize, col: usize, g: f32) {
    let widths = KB_ROWS[row];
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
    let lift = 2.0;
    let sides: Vec<(f32, f32)> = corners.iter().map(|&(x, y)| (x, y + 0.6)).collect();
    let tops: Vec<(f32, f32)> = corners.iter().map(|&(x, y)| (x, y - lift + 0.6)).collect();
    let side_path = poly(&sides);
    let top_path = poly(&tops);
    pen.stroke(&side_path, hex(side), 1.4, base);
    pen.fill(&side_path, hex(side), base);
    pen.stroke(&top_path, hex(top), 1.2, base);
    pen.fill(&top_path, hex(top), base);
    // A faint highlight on the upper half of the key top.
    let hl = poly(&[
        tops[0],
        tops[1],
        mid_pt(tops[1], tops[2]),
        mid_pt(tops[0], tops[3]),
    ]);
    pen.fill(&hl, hexa(0xFFFFFF, 0.28 * (1.0 - g)), base);
}

fn mid_pt(a: (f32, f32), b: (f32, f32)) -> (f32, f32) {
    ((a.0 + b.0) / 2.0, (a.1 + b.1) / 2.0)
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
        Species::Capybara => (CAPY_BODY, pal.outline),
        _ => (pal.fur, pal.outline),
    };
    let sleep_lift = pose.sleep * 4.0;
    // Soft shadows of the paws on the keys: darker and tighter when pressed.
    for paw in pose.paws {
        let near = paw.y > KB_Y - 20.0;
        if near {
            let a = (0.26 + 0.14 * paw.press) * (1.0 - pose.cover);
            let spread = 1.0 - 0.15 * paw.press;
            pen.glow(
                base,
                (paw.x + 3.0, paw.y + 10.0 + paw.press * 2.0),
                (17.0 * spread, 6.5 * spread),
                0x0C0E14,
                a,
            );
        }
    }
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
        // Light along the upper side of the arm makes it round.
        pen.stroke(&arm, hexa(0xFFFFFF, 0.14), 8.0, at(base, -4.0, -2.0));
    }
    for i in 0..2 {
        let paw = pose.paws[i];
        let (px, py) = (paw.x, paw.y + paw.press * 3.0 - sleep_lift);
        match species {
            Species::Capybara => {
                let shape = ellipse(px, py, 16.0, 12.0);
                pen.shape_vol(
                    &shape,
                    base,
                    CAPY_BODY,
                    hex(pal.outline),
                    2.2,
                    (px, py),
                    (16.0, 12.0),
                );
                for dx in [-5.0f32, 0.0, 5.0] {
                    pen.stroke(
                        &line(px + dx, py + 3.0, px + dx, py + 8.0),
                        hexa(pal.outline, 0.7),
                        1.5,
                        base,
                    );
                }
            }
            _ => {
                let shape = ellipse(px, py, 14.5, 11.5);
                pen.shape_vol(
                    &shape,
                    base,
                    0xFFE9CC,
                    hex(pal.outline),
                    2.2,
                    (px, py),
                    (14.5, 11.5),
                );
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
        _ => (HEAD_CX, 84.0),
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
        for species in Species::ALL {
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
        for species in Species::ALL {
            render(species, &pose);
        }
    }

    #[test]
    fn waving_tail_stays_on_the_canvas() {
        for species in [Species::Cat, Species::Dog] {
            for tail in [-18.0f32, 0.0, 18.0] {
                for step in 0..16 {
                    let pose = Pose {
                        tail,
                        wave: step as f32 * 0.4,
                        happy: 1.0,
                        ..Pose::default()
                    };
                    let pm = render(species, &pose);
                    let w = pm.width();
                    for y in 0..pm.height() {
                        let a = pm.pixel(w - 1, y).unwrap().alpha();
                        assert_eq!(a, 0, "{species:?} tail {tail} y {y}");
                    }
                }
            }
        }
    }

    #[test]
    fn cached_keyboard_matches_direct_drawing() {
        let mut cache = ArtCache::default();
        let base = Transform::from_scale(1.5, 1.5);
        let mut a = Pixmap::new(420, 476).unwrap();
        let mut b = Pixmap::new(420, 476).unwrap();
        let pose = Pose::default();
        let opts = ArtOptions { tangerine: true };
        for _ in 0..2 {
            a.fill(Color::TRANSPARENT);
            draw_pet_cached(&mut a.as_mut(), base, Species::Cat, &pose, opts, &mut cache);
        }
        draw_pet(&mut b.as_mut(), base, Species::Cat, &pose, opts);
        assert_eq!(a.data(), b.data());
    }

    #[test]
    fn moods_render() {
        for species in Species::ALL {
            let pose = Pose {
                focus: 1.0,
                worry: 0.6,
                tired: 0.7,
                sweat: 1.0,
                surprise: 0.5,
                bounce: -1.0,
                fruit: 25.0,
                ..Pose::default()
            };
            render(species, &pose);
        }
    }

    #[test]
    fn icon_renders() {
        for species in Species::ALL {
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
