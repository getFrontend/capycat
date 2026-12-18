//! Platform independent pet brain: turns key presses, clicks and time into a
//! [`Pose`] that the renderer draws. Nothing here touches the OS, so it is
//! fully unit-testable.

use crate::i18n;
use crate::stats::{Day, Stats};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Species {
    Capybara,
    Cat,
    Dog,
    Panda,
    Duck,
    Pig,
}

impl Species {
    /// Every pet, in menu order.
    pub const ALL: [Species; 6] = [
        Species::Capybara,
        Species::Cat,
        Species::Dog,
        Species::Panda,
        Species::Duck,
        Species::Pig,
    ];

    /// Short name used in the settings file.
    pub fn key(self) -> &'static str {
        match self {
            Species::Capybara => "capybara",
            Species::Cat => "cat",
            Species::Dog => "dog",
            Species::Panda => "panda",
            Species::Duck => "duck",
            Species::Pig => "pig",
        }
    }

    pub fn from_key(key: &str) -> Option<Species> {
        Species::ALL.into_iter().find(|s| s.key() == key)
    }
}

// ---------------------------------------------------------------------------
// Canvas and keyboard geometry (logical pixels, shared with the renderer)
// ---------------------------------------------------------------------------

pub const CANVAS_W: f32 = 280.0;
pub const CANVAS_H: f32 = 317.0;
/// Head centre in logical canvas coordinates (used for eye tracking).
pub const HEAD_CX: f32 = 140.0;
pub const HEAD_CY: f32 = 158.0;

// The keyboard lies on the desk in front of the pet and faces the pet, like a
// real one would: the space bar is next to the pet's paws, the number row is
// nearest to the viewer. It is drawn in perspective: the far edge (next to the
// pet) is narrower than the near edge.

/// Far (pet side) edge of the keyboard deck.
pub const KB_Y: f32 = 246.0;
/// Depth of the deck on screen.
pub const KB_D: f32 = 57.0;
/// Thickness of the front lip below the deck.
pub const KB_LIP: f32 = 11.0;
pub const KB_W_FAR: f32 = 188.0;
pub const KB_W_NEAR: f32 = 224.0;
/// Padding between the deck edge and the keys, in deck fractions.
pub const KB_PAD_U: f32 = 0.035;
pub const KB_PAD_V: f32 = 0.07;

pub const PAW_REST: [(f32, f32); 2] = [(106.0, 236.0), (174.0, 236.0)];

/// Key widths in standard key units for a compact 60% layout, from the
/// number row (row 0) down to the space bar row (row 4). Each row is 15 units.
pub const KB_ROWS: [&[f32]; 5] = [
    &[
        1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 2.0,
    ],
    &[
        1.5, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.5,
    ],
    &[
        1.75, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 2.25,
    ],
    &[2.25, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 2.75],
    &[1.25, 1.25, 1.25, 6.25, 1.25, 1.25, 1.25, 1.25],
];
pub const KB_UNITS: f32 = 15.0;
pub const SPACE_ROW: u8 = 4;
pub const SPACE_IDX: u8 = 3;

/// Projects a point of the deck to the canvas. `u` runs 0..1 from the left
/// edge to the right edge *as the viewer sees it*, `v` from the far edge
/// (next to the pet) to the near edge.
pub fn kb_point(u: f32, v: f32) -> (f32, f32) {
    let w = KB_W_FAR + (KB_W_NEAR - KB_W_FAR) * v;
    (HEAD_CX + (u - 0.5) * w, KB_Y + v * KB_D)
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct KeyCell {
    pub row: u8,
    pub col: u8,
}

impl KeyCell {
    /// Key rectangle in deck coordinates (u0, v0, u1, v1) as the viewer sees
    /// it. The keyboard faces the pet, so it is rotated 180 degrees for us.
    pub fn uv_rect(self) -> (f32, f32, f32, f32) {
        let widths = KB_ROWS[self.row as usize];
        let col = (self.col as usize).min(widths.len() - 1);
        let x0: f32 = widths[..col].iter().sum();
        let x1 = x0 + widths[col];
        // Keyboard frame: x across from its own left, y from the number row.
        let (y0, y1) = (self.row as f32, self.row as f32 + 1.0);
        let su = 1.0 - 2.0 * KB_PAD_U;
        let sv = 1.0 - 2.0 * KB_PAD_V;
        let u = |x: f32| KB_PAD_U + su * (1.0 - x / KB_UNITS);
        let v = |y: f32| KB_PAD_V + sv * (1.0 - y / 5.0);
        (u(x1), v(y1), u(x0), v(y0))
    }

    /// Centre of the key on the canvas.
    pub fn center(self) -> (f32, f32) {
        let (u0, v0, u1, v1) = self.uv_rect();
        kb_point((u0 + u1) / 2.0, (v0 + v1) / 2.0)
    }

    pub fn is_space(self) -> bool {
        self.row == SPACE_ROW && self.col == SPACE_IDX
    }
}

const LETTER_ROWS: [(u8, u8, &str); 3] =
    [(1, 1, "QWERTYUIOP"), (2, 1, "ASDFGHJKL"), (3, 1, "ZXCVBNM")];

/// Maps a Windows virtual-key code to a key of the drawn keyboard. Virtual
/// keys do not depend on the active layout, so Ukrainian typing works the same
/// as Latin typing.
pub fn key_cell(vk: u32) -> KeyCell {
    let k = |row: u8, col: u8| KeyCell { row, col };
    match vk {
        0x41..=0x5A => {
            let ch = vk as u8 as char;
            for (row, first, letters) in LETTER_ROWS {
                if let Some(i) = letters.find(ch) {
                    return k(row, first + i as u8);
                }
            }
            k(2, 5)
        }
        0x31..=0x39 => k(0, (vk - 0x30) as u8),
        0x30 => k(0, 10),
        0xC0 | 0x1B => k(0, 0),                       // ` and Esc
        0xBD => k(0, 11),                             // -
        0xBB => k(0, 12),                             // =
        0x08 | 0x2E => k(0, 13),                      // Backspace, Delete
        0x09 => k(1, 0),                              // Tab
        0xDB => k(1, 11),                             // [
        0xDD => k(1, 12),                             // ]
        0xDC => k(1, 13),                             // backslash
        0x14 => k(2, 0),                              // Caps Lock
        0xBA => k(2, 10),                             // ;
        0xDE => k(2, 11),                             // '
        0x0D => k(2, 12),                             // Enter
        0x10 | 0xA0 => k(3, 0),                       // Shift
        0xBC => k(3, 8),                              // ,
        0xBE => k(3, 9),                              // .
        0xBF => k(3, 10),                             // /
        0xA1 => k(3, 11),                             // right Shift
        0x11 | 0xA2 => k(4, 0),                       // Ctrl
        0x5B => k(4, 1),                              // Win
        0x12 | 0xA4 => k(4, 2),                       // Alt
        0x20 => k(4, SPACE_IDX),                      // Space
        0xA5 => k(4, 4),                              // right Alt
        0x5C => k(4, 5),                              // right Win
        0x5D | 0x25 | 0x28 => k(4, 6),                // Menu, Left, Down
        0xA3 | 0x26 | 0x27 => k(4, 7),                // right Ctrl, Up, Right
        0x70..=0x7B => k(0, ((vk - 0x70) + 1) as u8), // F1..F12 on the number row
        other => {
            let row = 1 + (other % 3) as u8;
            let len = KB_ROWS[row as usize].len() as u32;
            k(row, (1 + (other / 3) % (len - 2)) as u8)
        }
    }
}

// ---------------------------------------------------------------------------
// Pose
// ---------------------------------------------------------------------------

#[derive(Clone, Copy, PartialEq, Debug, Default)]
pub struct Paw {
    pub x: f32,
    pub y: f32,
    /// 1.0 right when a key is hit, fades to 0.
    pub press: f32,
}

#[derive(Clone, Copy, PartialEq, Debug, Default)]
pub struct LitKey {
    pub row: u8,
    pub col: u8,
    pub glow: f32,
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Pose {
    /// -1..1, drives the slow chest movement.
    pub breath: f32,
    /// 0 open .. 1 closed.
    pub blink: f32,
    /// Eye direction, each axis -1..1.
    pub look: (f32, f32),
    /// Head roll in degrees.
    pub roll: f32,
    pub head_dy: f32,
    pub paws: [Paw; 2],
    /// Tail swing in degrees (cat only).
    pub tail: f32,
    pub ears: [f32; 2],
    /// 0..1, happy eyes and blush.
    pub happy: f32,
    /// 0 awake .. 1 asleep.
    pub sleep: f32,
    pub lit: [LitKey; 3],
    /// 0..1, paws over the eyes while a password is typed.
    pub cover: f32,
    /// 0..1, wide eyes (Caps Lock).
    pub surprise: f32,
    /// Typing speed shown on the keyboard, keys per minute (0 = hidden).
    pub speed: u32,
    /// Little particles: paw prints, hearts, stars, "Z".
    pub fx: [Fx; FX_SLOTS],
    /// 0..1, fast typing: determined brows, squinting, tongue out.
    pub focus: f32,
    /// 0..1, after many Backspaces: worried brows and a wobbly mouth.
    pub worry: f32,
    /// 0..1, long session or drowsy: heavy eyelids.
    pub tired: f32,
    /// 0..1, very fast typing: a sweat drop.
    pub sweat: f32,
    /// -1..1, springy bounce of the whole body on key presses.
    pub bounce: f32,
    /// Tangerine wobble in degrees (springy, follows the head).
    pub fruit: f32,
    /// Phase of the wave that runs along the cat's tail, radians.
    pub wave: f32,
}

pub const FX_SLOTS: usize = 8;

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum FxKind {
    #[default]
    Paw,
    Heart,
    Star,
    Zzz,
}

impl FxKind {
    /// Lifetime in seconds.
    fn life(self) -> f32 {
        match self {
            FxKind::Paw => 0.8,
            FxKind::Heart => 1.3,
            FxKind::Star => 1.0,
            FxKind::Zzz => 2.4,
        }
    }
}

#[derive(Clone, Copy, PartialEq, Debug, Default)]
pub struct Fx {
    pub x: f32,
    pub y: f32,
    /// 0 = just born, 1 = gone. Only drawn while `active`.
    pub age: f32,
    pub active: bool,
    pub kind: FxKind,
    /// Sideways drift, logical pixels over the whole life.
    pub drift: f32,
}

/// A damped spring: gives motion a little overshoot instead of a hard stop.
#[derive(Clone, Copy, Default)]
struct Spring {
    x: f32,
    v: f32,
}

impl Spring {
    fn step(&mut self, target: f32, stiffness: f32, damping: f32, dt: f32) {
        // Semi-implicit Euler in small steps stays stable at 12 fps too.
        let n = (dt / 0.008).ceil().max(1.0);
        let h = dt / n;
        for _ in 0..n as usize {
            self.v += ((target - self.x) * stiffness - self.v * damping) * h;
            self.x += self.v * h;
        }
    }

    fn moving(&self, target: f32) -> bool {
        (self.x - target).abs() > 0.01 || self.v.abs() > 0.05
    }
}

impl Default for Pose {
    fn default() -> Self {
        Pose {
            breath: 0.0,
            blink: 0.0,
            look: (0.0, 0.0),
            roll: 0.0,
            head_dy: 0.0,
            paws: [
                Paw {
                    x: PAW_REST[0].0,
                    y: PAW_REST[0].1,
                    press: 0.0,
                },
                Paw {
                    x: PAW_REST[1].0,
                    y: PAW_REST[1].1,
                    press: 0.0,
                },
            ],
            tail: 0.0,
            ears: [0.0; 2],
            happy: 0.0,
            sleep: 0.0,
            lit: [LitKey::default(); 3],
            cover: 0.0,
            surprise: 0.0,
            speed: 0,
            fx: [Fx::default(); FX_SLOTS],
            focus: 0.0,
            worry: 0.0,
            tired: 0.0,
            sweat: 0.0,
            bounce: 0.0,
            fruit: 0.0,
            wave: 0.0,
        }
    }
}

/// Where the paws go to cover the eyes, per species.
fn eye_cover_pos(species: Species, i: usize) -> (f32, f32) {
    let (dx, dy) = match species {
        Species::Capybara => (44.0, -14.0),
        Species::Cat => (30.0, -2.0),
        _ => (28.0, -4.0),
    };
    let sx = if i == 0 { -1.0 } else { 1.0 };
    (HEAD_CX + sx * dx, HEAD_CY + dy)
}

fn is_modifier(vk: u32) -> bool {
    matches!(vk, 0x10..=0x12 | 0x14 | 0xA0..=0xA5 | 0x5B | 0x5C)
}

const SPEED_WINDOW: f32 = 10.0;
const CD_SAVE: usize = 0;
const CD_BACKSPACE: usize = 1;
const CD_CAPS: usize = 2;
const CD_PRIVACY: usize = 3;
const CD_RECORD: usize = 4;

// ---------------------------------------------------------------------------
// Pet
// ---------------------------------------------------------------------------

struct Rng(u32);

impl Rng {
    fn next_u32(&mut self) -> u32 {
        let mut x = self.0;
        x ^= x << 13;
        x ^= x >> 17;
        x ^= x << 5;
        self.0 = x;
        x
    }

    fn unit(&mut self) -> f32 {
        (self.next_u32() >> 8) as f32 / (1u32 << 24) as f32
    }

    fn range(&mut self, lo: f32, hi: f32) -> f32 {
        lo + (hi - lo) * self.unit()
    }
}

#[derive(Clone, Debug)]
struct Bubble {
    text: String,
    ttl: f32,
}

struct PawState {
    target: (f32, f32),
    pos: (f32, f32),
    press: f32,
    hold: f32,
}

pub struct Pet {
    species: Species,
    rng: Rng,
    t: f32,
    idle: f32,
    energy: f32,
    kick: f32,
    happy: f32,
    sleep: f32,
    paused: bool,
    blink_in: f32,
    blink_t: f32,
    ear_in: f32,
    ear_t: f32,
    ear_which: usize,
    paws: [PawState; 2],
    space_toggle: bool,
    lit: [LitKey; 3],
    lit_next: usize,
    look: (f32, f32),
    bubble: Option<Bubble>,
    bubble_rev: u32,
    bubbles_enabled: bool,
    total_keys: u64,
    active_secs: f32,
    drowsy_said: bool,
    sleep_said: bool,
    busy: bool,
    privacy: bool,
    cover: f32,
    surprise: f32,
    caps_on: bool,
    backspace_run: u32,
    last_backspace: f32,
    cooldown: [f32; 5],
    key_times: [f32; 128],
    key_next: usize,
    burst_start: f32,
    last_key_t: f32,
    speed_vis: f32,
    speed_kpm: u32,
    speed_check: f32,
    stats: Stats,
    fx: [Fx; FX_SLOTS],
    fx_next: usize,
    focus: f32,
    worry: f32,
    sweat: f32,
    bounce: Spring,
    fruit: Spring,
    zzz_in: f32,
    wave: f32,
    last: Pose,
    last_rev: u32,
    pose: Pose,
}

fn q(v: f32, step: f32) -> f32 {
    (v / step).round() * step
}

impl Pet {
    pub fn new(species: Species, seed: u32) -> Pet {
        let mut rng = Rng(seed | 1);
        let blink_in = rng.range(1.5, 4.0);
        let ear_in = rng.range(3.0, 7.0);
        let paws = [0, 1].map(|i| PawState {
            target: PAW_REST[i],
            pos: PAW_REST[i],
            press: 0.0,
            hold: 0.0,
        });
        let mut pet = Pet {
            species,
            rng,
            t: 0.0,
            idle: 0.0,
            energy: 0.0,
            kick: 0.0,
            happy: 0.0,
            sleep: 0.0,
            paused: false,
            blink_in,
            blink_t: -1.0,
            ear_in,
            ear_t: -1.0,
            ear_which: 0,
            paws,
            space_toggle: false,
            lit: [LitKey::default(); 3],
            lit_next: 0,
            look: (0.0, 0.0),
            bubble: None,
            bubble_rev: 0,
            bubbles_enabled: true,
            total_keys: 0,
            active_secs: 0.0,
            drowsy_said: false,
            sleep_said: false,
            busy: true,
            privacy: false,
            cover: 0.0,
            surprise: 0.0,
            caps_on: false,
            backspace_run: 0,
            last_backspace: -10.0,
            cooldown: [0.0; 5],
            key_times: [f32::NEG_INFINITY; 128],
            key_next: 0,
            burst_start: 0.0,
            last_key_t: -100.0,
            speed_vis: 0.0,
            speed_kpm: 0,
            speed_check: 0.0,
            stats: Stats::default(),
            fx: [Fx::default(); FX_SLOTS],
            fx_next: 0,
            focus: 0.0,
            worry: 0.0,
            sweat: 0.0,
            bounce: Spring::default(),
            fruit: Spring::default(),
            zzz_in: 1.0,
            wave: 0.0,
            last: Pose::default(),
            last_rev: 0,
            pose: Pose::default(),
        };
        pet.say(i18n::greeting(species).to_string(), 4.5);
        pet
    }

    pub fn species(&self) -> Species {
        self.species
    }

    pub fn set_species(&mut self, species: Species) {
        if self.species != species {
            self.species = species;
            self.say(i18n::greeting(species).to_string(), 4.0);
            self.busy = true;
        }
    }

    pub fn set_bubbles_enabled(&mut self, on: bool) {
        self.bubbles_enabled = on;
        if !on && self.bubble.take().is_some() {
            self.bubble_rev += 1;
        }
    }

    pub fn set_paused(&mut self, paused: bool) {
        if self.paused != paused {
            self.paused = paused;
            self.busy = true;
            if paused {
                self.say(i18n::paused_note(self.species).to_string(), 3.0);
            }
        }
    }

    /// A password field has (or lost) keyboard focus: keys are ignored and
    /// the pet covers its eyes.
    pub fn set_privacy(&mut self, on: bool) {
        if self.privacy == on {
            return;
        }
        self.privacy = on;
        self.busy = true;
        if on {
            self.energy = 0.0;
            if self.cooldown[CD_PRIVACY] <= 0.0 {
                self.cooldown[CD_PRIVACY] = 60.0;
                self.say(i18n::privacy(self.species).to_string(), 2.2);
            }
        }
    }

    pub fn privacy(&self) -> bool {
        self.privacy
    }

    /// Initial Caps Lock state, so the pet knows which press turns it on.
    pub fn set_caps(&mut self, on: bool) {
        self.caps_on = on;
    }

    pub fn set_day(&mut self, day: Day) {
        self.stats.roll_to(day);
    }

    pub fn set_stats(&mut self, stats: Stats) {
        self.stats = stats;
    }

    pub fn stats(&self) -> &Stats {
        &self.stats
    }

    /// Current typing speed, keys per minute.
    pub fn speed(&self) -> u32 {
        self.speed_kpm
    }

    fn spawn_fx(&mut self, kind: FxKind, (x, y): (f32, f32)) {
        let drift = self.rng.range(-10.0, 10.0);
        self.fx[self.fx_next] = Fx {
            x,
            y: y - 6.0,
            age: 0.0,
            active: true,
            kind,
            drift,
        };
        self.fx_next = (self.fx_next + 1) % self.fx.len();
    }

    /// A few particles around the top of the head.
    fn burst(&mut self, kind: FxKind, n: usize) {
        for i in 0..n {
            let x =
                HEAD_CX + (i as f32 - (n as f32 - 1.0) / 2.0) * 34.0 + self.rng.range(-6.0, 6.0);
            let y = HEAD_CY - 52.0 + self.rng.range(-8.0, 8.0);
            self.spawn_fx(kind, (x, y));
        }
    }

    pub fn total_keys(&self) -> u64 {
        self.total_keys
    }

    /// Shows a message from the shell (for instance a permission hint).
    pub fn notice(&mut self, text: &str, secs: f32) {
        self.say(text.to_string(), secs);
    }

    pub fn bubble(&self) -> Option<&str> {
        self.bubble.as_ref().map(|b| b.text.as_str())
    }

    /// True while the animation needs a fast timer (about 60 fps).
    pub fn is_busy(&self) -> bool {
        self.busy
    }

    pub fn pose(&self) -> &Pose {
        &self.pose
    }

    fn say(&mut self, text: String, secs: f32) {
        if !self.bubbles_enabled {
            return;
        }
        self.bubble = Some(Bubble { text, ttl: secs });
        self.bubble_rev += 1;
    }

    /// Called for every fresh key press (not for auto-repeat). Only the key
    /// code is used to pick a paw; nothing about it is stored.
    pub fn key_down(&mut self, vk: u32, ctrl: bool) {
        if self.paused || self.privacy {
            return;
        }
        let was_asleep = self.sleep > 0.5;
        let was_away = self.idle > 20.0;
        self.idle = 0.0;
        self.drowsy_said = false;
        self.sleep_said = false;
        self.energy = (self.energy + 0.18).min(1.0);
        self.kick = 1.0;
        self.bounce.v -= 6.0;
        self.fruit.v += self.rng.range(-60.0, 60.0);
        self.total_keys += 1;
        self.busy = true;
        self.stats.add_key();

        // Speed: only real typing keys count, not modifiers.
        if !is_modifier(vk) {
            if self.t - self.last_key_t > 3.0 {
                self.burst_start = self.t;
            }
            self.last_key_t = self.t;
            self.key_times[self.key_next] = self.t;
            self.key_next = (self.key_next + 1) % self.key_times.len();
            self.speed_vis = 4.0;
        }

        let cell = key_cell(vk);
        let (cx, cy) = cell.center();
        // The paw on the same side of the screen hits the key; the space bar
        // is shared, paws take turns.
        let i = if cell.is_space() {
            self.space_toggle = !self.space_toggle;
            self.space_toggle as usize
        } else if cx < HEAD_CX {
            0
        } else {
            1
        };
        let paw = &mut self.paws[i];
        paw.target = (cx, cy - 3.0);
        paw.press = 1.0;
        paw.hold = 0.35;

        let reacted = self.react(vk, ctrl, (cx, cy));

        self.lit[self.lit_next] = LitKey {
            row: cell.row,
            col: cell.col,
            glow: 1.0,
        };
        self.lit_next = (self.lit_next + 1) % self.lit.len();

        if reacted {
            // The reaction already said something.
        } else if was_asleep || was_away {
            let line = i18n::welcome_back(self.species).to_string();
            self.say(line, 3.0);
        } else if self.total_keys % 500 == 0 {
            self.happy = self.happy.max(0.8);
            self.burst(FxKind::Star, 3);
            let line = i18n::milestone(self.species, self.total_keys);
            self.say(line, 3.5);
        }
    }

    /// Special keys get their own little reactions. Returns true if the pet
    /// said something.
    fn react(&mut self, vk: u32, ctrl: bool, key_pos: (f32, f32)) -> bool {
        match vk {
            0x0D => {
                self.spawn_fx(FxKind::Paw, key_pos);
                false
            }
            0x08 => {
                self.backspace_run = if self.t - self.last_backspace < 1.2 {
                    self.backspace_run + 1
                } else {
                    1
                };
                self.last_backspace = self.t;
                if self.backspace_run >= 3 {
                    self.worry = 1.0;
                }
                if self.backspace_run >= 5 && self.cooldown[CD_BACKSPACE] <= 0.0 {
                    self.cooldown[CD_BACKSPACE] = 45.0;
                    self.backspace_run = 0;
                    self.say(i18n::many_backspaces(self.species).to_string(), 2.8);
                    return true;
                }
                false
            }
            0x53 if ctrl => {
                self.spawn_fx(FxKind::Star, key_pos);
                self.happy = self.happy.max(0.8);
                if self.cooldown[CD_SAVE] <= 0.0 {
                    self.cooldown[CD_SAVE] = 10.0;
                    self.say(i18n::saved(self.species).to_string(), 2.2);
                    return true;
                }
                false
            }
            0x14 => {
                self.caps_on = !self.caps_on;
                if self.caps_on {
                    self.surprise = 1.0;
                    self.bounce.v -= 14.0;
                    self.fruit.v += 160.0;
                    if self.cooldown[CD_CAPS] <= 0.0 {
                        self.cooldown[CD_CAPS] = 20.0;
                        self.say(i18n::caps_lock(self.species).to_string(), 2.4);
                        return true;
                    }
                }
                false
            }
            _ => false,
        }
    }

    fn measure_speed(&self) -> u32 {
        let since = self.t - SPEED_WINDOW;
        let count = self.key_times.iter().filter(|&&k| k > since).count();
        if count < 4 || self.t - self.last_key_t > 3.0 {
            return 0;
        }
        let window = (self.t - self.burst_start).clamp(3.0, SPEED_WINDOW);
        let kpm = count as f32 / window * 60.0;
        ((kpm / 5.0).round() * 5.0) as u32
    }

    pub fn click(&mut self) {
        self.happy = 1.0;
        self.idle = 0.0;
        self.busy = true;
        self.ear_in = 0.0;
        self.bounce.v -= 18.0;
        self.fruit.v += 220.0;
        self.burst(FxKind::Heart, 3);
        let pick = self.rng.next_u32() as usize;
        let line = i18n::click_line(self.species, pick).to_string();
        self.say(line, 2.8);
    }

    /// Advances the simulation. `cursor` is the mouse position relative to the
    /// pet's head in logical pixels, if known. Returns true when something
    /// visible changed and the window needs a repaint.
    pub fn update(&mut self, dt: f32, cursor: Option<(f32, f32)>) -> bool {
        let dt = dt.clamp(0.0, 0.25);
        self.t += dt;
        self.idle += dt;
        self.energy = (self.energy - dt * 0.6).max(0.0);
        self.kick = (self.kick - dt * 8.0).max(0.0);
        self.happy = (self.happy - dt / 2.5).max(0.0);
        self.surprise = (self.surprise - dt / 1.6).max(0.0);
        for c in self.cooldown.iter_mut() {
            *c = (*c - dt).max(0.0);
        }
        let cover_target = if self.privacy { 1.0 } else { 0.0 };
        self.cover += (cover_target - self.cover) * (dt * 10.0).min(1.0);
        if (cover_target - self.cover).abs() < 0.01 {
            self.cover = cover_target;
        }

        // Typing speed and records.
        self.speed_vis = (self.speed_vis - dt).max(0.0);
        self.speed_kpm = self.measure_speed();
        self.speed_check -= dt;
        if self.speed_check <= 0.0 {
            self.speed_check = 1.0;
            if self.t - self.burst_start >= SPEED_WINDOW && self.speed_kpm >= 60 {
                let kpm = self.speed_kpm;
                if self.stats.offer_speed(kpm) && self.cooldown[CD_RECORD] <= 0.0 {
                    self.cooldown[CD_RECORD] = 30.0;
                    self.happy = self.happy.max(0.9);
                    self.burst(FxKind::Star, 3);
                    let line = i18n::new_record(self.species, kpm);
                    self.say(line, 3.5);
                }
            }
        }
        // Sleepy "Z" float up slowly; they do not need the fast timer.
        if self.sleep > 0.8 {
            self.zzz_in -= dt;
            if self.zzz_in <= 0.0 {
                self.zzz_in = 1.8;
                let side = match self.species {
                    Species::Capybara => 62.0,
                    _ => 54.0,
                };
                self.spawn_fx(FxKind::Zzz, (HEAD_CX + side, HEAD_CY - 40.0));
            }
        } else {
            self.zzz_in = 0.6;
        }
        let mut fx_active = false;
        for f in self.fx.iter_mut().filter(|f| f.active) {
            f.age += dt / f.kind.life();
            if f.age >= 1.0 {
                f.active = false;
            } else if f.kind != FxKind::Zzz {
                fx_active = true;
            }
        }

        // Moods: focused when typing fast, worried after many Backspaces,
        // tired after a long session or when nothing happens for a while.
        let typing_now = self.t - self.last_key_t < 1.5;
        let focus_target = if typing_now && self.speed_kpm >= 260 {
            1.0
        } else {
            0.0
        };
        let rate = if focus_target > self.focus { 1.5 } else { 0.9 };
        self.focus += (focus_target - self.focus) * (dt * rate).min(1.0);
        if (focus_target - self.focus).abs() < 0.01 {
            self.focus = focus_target;
        }
        self.worry = (self.worry - dt / 2.5).max(0.0);
        let sweat_target = if typing_now && self.speed_kpm >= 380 {
            1.0
        } else {
            0.0
        };
        self.sweat += (sweat_target - self.sweat) * (dt * 2.0).min(1.0);
        if (sweat_target - self.sweat).abs() < 0.01 {
            self.sweat = sweat_target;
        }

        // Long uninterrupted typing leads to a gentle break reminder.
        if self.idle < 10.0 && !self.paused {
            self.active_secs += dt;
            if self.active_secs > 45.0 * 60.0 {
                self.active_secs = 0.0;
                let line = i18n::break_reminder(self.species).to_string();
                self.say(line, 6.0);
            }
        } else if self.idle > 120.0 {
            self.active_secs = 0.0;
        }

        // Sleepiness.
        if !self.paused && !self.drowsy_said && self.idle > 60.0 && self.idle < 100.0 {
            self.drowsy_said = true;
            let line = i18n::drowsy(self.species).to_string();
            self.say(line, 3.5);
        }
        let sleep_target = if self.paused || self.idle > 120.0 {
            1.0
        } else {
            0.0
        };
        self.sleep += (sleep_target - self.sleep) * (dt * 1.6).min(1.0);
        if (sleep_target - self.sleep).abs() < 0.004 {
            self.sleep = sleep_target;
        }
        if sleep_target == 1.0 && !self.paused && !self.sleep_said && self.sleep > 0.8 {
            self.sleep_said = true;
            let line = i18n::sleepy(self.species).to_string();
            self.say(line, 4.0);
        }

        // Blinking (sometimes twice in a row).
        self.blink_in -= dt;
        if self.blink_in <= 0.0 && self.blink_t < 0.0 {
            self.blink_t = 0.0;
            self.blink_in = if self.rng.unit() < 0.2 {
                0.25
            } else {
                self.rng.range(2.0, 5.5)
            };
        }
        let mut blink = 0.0;
        if self.blink_t >= 0.0 {
            self.blink_t += dt;
            let phase = self.blink_t / 0.16;
            if phase >= 1.0 {
                self.blink_t = -1.0;
            } else {
                blink = 1.0 - (phase * 2.0 - 1.0).abs();
            }
        }

        // Ear twitch.
        self.ear_in -= dt;
        if self.ear_in <= 0.0 && self.ear_t < 0.0 {
            self.ear_t = 0.0;
            self.ear_which = (self.rng.next_u32() & 1) as usize;
            self.ear_in = self.rng.range(3.0, 8.0);
        }
        let mut twitch = 0.0;
        if self.ear_t >= 0.0 {
            self.ear_t += dt;
            let phase = self.ear_t / 0.3;
            if phase >= 1.0 {
                self.ear_t = -1.0;
            } else {
                twitch = (phase * std::f32::consts::PI * 2.0).sin() * (1.0 - phase);
            }
        }
        let mut ears = [0.0; 2];
        ears[self.ear_which] = twitch * 14.0;

        // Eyes follow the cursor, or the keyboard while typing.
        let mut target = match cursor {
            Some((dx, dy)) => {
                let len = (dx * dx + dy * dy).sqrt().max(1.0);
                let reach = (len / 220.0).min(1.0);
                (dx / len * reach, dy / len * reach)
            }
            None => (0.0, 0.0),
        };
        let typing = self.energy.min(0.6) / 0.6;
        target.0 *= 1.0 - 0.6 * typing;
        target.1 = target.1 * (1.0 - typing) + 0.75 * typing;
        let k = (dt * 9.0).min(1.0);
        let prev_look = self.look;
        self.look.0 += (target.0 - self.look.0) * k;
        self.look.1 += (target.1 - self.look.1) * k;
        let look_moving = (target.0 - self.look.0).abs() + (target.1 - self.look.1).abs() > 0.02
            || (prev_look.0 - self.look.0).abs() + (prev_look.1 - self.look.1).abs() > 0.002;

        // Paws.
        let mut paws_moving = false;
        for i in 0..2 {
            let p = &mut self.paws[i];
            p.press = (p.press - dt / 0.14).max(0.0);
            p.hold -= dt;
            if self.privacy {
                p.target = eye_cover_pos(self.species, i);
                p.hold = 0.3;
            } else if p.hold <= 0.0 {
                p.target = PAW_REST[i];
            }
            let k = (dt * 26.0).min(1.0);
            p.pos.0 += (p.target.0 - p.pos.0) * k;
            p.pos.1 += (p.target.1 - p.pos.1) * k;
            if (p.target.0 - p.pos.0).abs() + (p.target.1 - p.pos.1).abs() > 0.15 || p.press > 0.0 {
                paws_moving = true;
            }
        }
        let mut lit_active = false;
        for l in self.lit.iter_mut() {
            l.glow = (l.glow - dt / 0.25).max(0.0);
            lit_active |= l.glow > 0.0;
        }

        // Bubble lifetime.
        if let Some(b) = self.bubble.as_mut() {
            b.ttl -= dt;
            if b.ttl <= 0.0 {
                self.bubble = None;
                self.bubble_rev += 1;
            }
        }

        // Compose the pose.
        let (breath_period, tail_amp) = match self.species {
            Species::Capybara => (4.6, 0.0),
            Species::Cat => (3.2, 1.0),
            Species::Dog => (3.0, 0.0),
            Species::Panda => (4.4, 0.0),
            Species::Duck => (2.8, 0.0),
            Species::Pig => (3.8, 0.0),
        };
        let breath = (self.t * std::f32::consts::TAU / breath_period).sin();
        let sleepy_droop = self.sleep * 7.0;
        let sway = (self.t * 6.0).sin() * self.energy * 1.2;
        let tail = tail_amp
            * ((self.t * 1.3).sin() * 6.0
                + (self.t * 7.0).sin() * self.energy * 6.0
                + self.happy * 6.0 * (self.t * 12.0).sin());
        let wave_speed = 2.6 * (1.0 - 0.75 * self.sleep) + self.energy * 3.0 + self.happy * 4.0;
        self.wave = (self.wave + dt * wave_speed) % std::f32::consts::TAU;
        let roll = self.look.0 * 3.0 + sway + self.sleep * 5.0;

        // Springs: a bounce of the body on every key, and the tangerine
        // that lags behind the head like a real fruit would.
        self.bounce.step(0.0, 220.0, 14.0, dt);
        let fruit_target = -roll * 0.7;
        self.fruit.step(fruit_target, 70.0, 3.5, dt);
        self.fruit.x = self.fruit.x.clamp(-25.0, 25.0);
        let long_session = ((self.active_secs - 20.0 * 60.0) / (25.0 * 60.0)).clamp(0.0, 0.7);
        let drowsy = ((self.idle - 40.0) / 60.0).clamp(0.0, 0.6) * (1.0 - self.sleep);
        let tired = long_session.max(drowsy) * (1.0 - self.happy);
        let pose = Pose {
            breath: q(breath, 0.125),
            blink: q(blink, 0.1),
            look: (q(self.look.0, 0.02), q(self.look.1, 0.02)),
            roll: q(roll, 0.25),
            head_dy: q(
                -self.bounce.x.clamp(-1.0, 1.0) * 3.0 + sleepy_droop + breath * 1.2,
                0.25,
            ),
            paws: [0, 1].map(|i| Paw {
                x: q(self.paws[i].pos.0, 0.25),
                y: q(self.paws[i].pos.1, 0.25),
                press: q(self.paws[i].press, 0.1),
            }),
            tail: q(tail, 2.0),
            ears: [q(ears[0], 1.0), q(ears[1], 1.0)],
            happy: q(self.happy, 0.05),
            sleep: q(self.sleep, 0.05),
            cover: q(self.cover, 0.05),
            surprise: q(self.surprise, 0.05),
            speed: if self.speed_vis > 0.0 {
                self.speed_kpm
            } else {
                0
            },
            fx: self.fx.map(|f| Fx {
                age: q(f.age, 0.04),
                ..f
            }),
            lit: self.lit.map(|l| LitKey {
                glow: q(l.glow, 0.1),
                ..l
            }),
            focus: q(self.focus, 0.05),
            worry: q(self.worry, 0.05),
            tired: q(tired, 0.05),
            sweat: q(self.sweat, 0.05),
            bounce: q(self.bounce.x.clamp(-1.0, 1.0), 0.04),
            fruit: q(self.fruit.x, 0.5),
            wave: if tail_amp > 0.0 || self.species == Species::Dog || self.happy > 0.0 {
                q(self.wave, 0.2)
            } else {
                0.0
            },
        };
        self.pose = pose;

        self.busy = self.idle < 2.5
            || self.happy > 0.0
            || blink > 0.0
            || twitch != 0.0
            || look_moving
            || paws_moving
            || lit_active
            || (sleep_target - self.sleep).abs() > 0.004
            || self.kick > 0.0
            || fx_active
            || self.surprise > 0.0
            || self.worry > 0.0
            || (focus_target - self.focus).abs() > 0.0
            || (sweat_target - self.sweat).abs() > 0.0
            || self.bounce.moving(0.0)
            || self.fruit.moving(fruit_target)
            || (cover_target - self.cover).abs() > 0.0;

        let changed = self.pose != self.last || self.bubble_rev != self.last_rev;
        self.last = self.pose;
        self.last_rev = self.bubble_rev;
        changed
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keyboard_faces_the_pet() {
        // The keyboard is seen from the opposite side: the space bar is next to
        // the pet (top), the number row next to the viewer (bottom), and the
        // left half of the keyboard (QWERT) appears on the viewer's right.
        let space = key_cell(0x20).center();
        let one = key_cell(0x31).center();
        assert!(space.1 < one.1);
        let a = key_cell(b'A' as u32).center();
        let l = key_cell(b'L' as u32).center();
        assert!(a.0 > l.0);
        assert!((space.0 - HEAD_CX).abs() < 12.0);
    }

    #[test]
    fn rows_fill_the_keyboard_width() {
        for row in KB_ROWS {
            let total: f32 = row.iter().sum();
            assert!((total - KB_UNITS).abs() < 1e-4);
        }
    }

    #[test]
    fn every_virtual_key_maps_inside_the_board() {
        for vk in 0..=255u32 {
            let c = key_cell(vk);
            assert!(
                (c.col as usize) < KB_ROWS[c.row as usize].len(),
                "vk {vk}: {c:?}"
            );
            let (x, y) = c.center();
            let (l, _) = kb_point(0.0, 1.0);
            let (r, _) = kb_point(1.0, 1.0);
            assert!(x > l && x < r, "vk {vk} x {x}");
            assert!(y > KB_Y && y < KB_Y + KB_D, "vk {vk} y {y}");
        }
    }

    #[test]
    fn typing_moves_the_right_paw() {
        let mut pet = Pet::new(Species::Cat, 7);
        // "L" is on the keyboard's right half, which the viewer sees on the left.
        let rest = pet.pose().paws[0].x;
        pet.key_down(b'L' as u32, false);
        for _ in 0..10 {
            pet.update(1.0 / 60.0, None);
        }
        assert!(pet.pose().paws[0].x != rest);
        assert!(pet.is_busy());
        assert_eq!(pet.total_keys(), 1);
    }

    #[test]
    fn falls_asleep_when_idle_and_wakes_on_key() {
        let mut pet = Pet::new(Species::Capybara, 3);
        for _ in 0..(140 * 10) {
            pet.update(0.1, None);
        }
        assert!(pet.pose().sleep > 0.95);
        pet.key_down(b'A' as u32, false);
        for _ in 0..60 {
            pet.update(0.1, None);
        }
        assert!(pet.pose().sleep < 0.05);
        assert!(pet.bubble().is_some() || pet.total_keys() == 1);
    }

    #[test]
    fn idle_pet_stops_being_busy() {
        let mut pet = Pet::new(Species::Capybara, 11);
        for _ in 0..100 {
            pet.update(0.1, None);
        }
        // After a few quiet seconds only blinks and breathing remain.
        let mut busy_frames = 0;
        for _ in 0..200 {
            pet.update(0.05, None);
            if pet.is_busy() {
                busy_frames += 1;
            }
        }
        assert!(
            busy_frames < 60,
            "busy for {busy_frames} of 200 idle frames"
        );
    }

    #[test]
    fn milestone_bubble_and_plural() {
        let mut pet = Pet::new(Species::Capybara, 5);
        for _ in 0..500 {
            pet.key_down(b'F' as u32, false);
            pet.update(0.01, None);
        }
        let text = pet.bubble().unwrap_or("").to_string();
        assert!(text.contains("500 клавіш"), "got {text:?}");
    }

    #[test]
    fn paused_pet_ignores_keys() {
        let mut pet = Pet::new(Species::Cat, 9);
        pet.set_paused(true);
        pet.key_down(b'A' as u32, false);
        assert_eq!(pet.total_keys(), 0);
    }

    #[test]
    fn bubble_expires() {
        let mut pet = Pet::new(Species::Cat, 9);
        assert!(pet.bubble().is_some());
        for _ in 0..100 {
            pet.update(0.1, None);
        }
        assert!(pet.bubble().is_none());
    }

    #[test]
    fn password_field_hides_keys_and_covers_eyes() {
        let mut pet = Pet::new(Species::Cat, 1);
        pet.set_privacy(true);
        pet.key_down(b'A' as u32, false);
        assert_eq!(pet.total_keys(), 0);
        assert_eq!(pet.stats().today_keys, 0);
        for _ in 0..30 {
            pet.update(1.0 / 60.0, None);
        }
        assert!(pet.pose().cover > 0.9);
        let eye = eye_cover_pos(Species::Cat, 0);
        assert!((pet.pose().paws[0].y - eye.1).abs() < 6.0);
        pet.set_privacy(false);
        for _ in 0..60 {
            pet.update(1.0 / 60.0, None);
        }
        assert_eq!(pet.pose().cover, 0.0);
    }

    #[test]
    fn ctrl_s_and_caps_lock_reactions() {
        let mut pet = Pet::new(Species::Capybara, 2);
        pet.key_down(0x53, true);
        assert_eq!(pet.bubble(), Some(i18n::saved(Species::Capybara)));
        pet.key_down(0x14, false);
        assert_eq!(pet.bubble(), Some(i18n::caps_lock(Species::Capybara)));
        // Turning Caps Lock off says nothing new.
        for _ in 0..50 {
            pet.update(0.1, None);
        }
        pet.key_down(0x14, false);
        assert!(pet.bubble().is_none());
    }

    #[test]
    fn enter_spawns_a_paw_print() {
        let mut pet = Pet::new(Species::Cat, 4);
        pet.key_down(0x0D, false);
        pet.update(0.01, None);
        assert!(pet.pose().fx.iter().any(|f| f.active));
        for _ in 0..20 {
            pet.update(0.1, None);
        }
        assert!(pet.pose().fx.iter().all(|f| !f.active));
    }

    #[test]
    fn typing_speed_is_measured() {
        let mut pet = Pet::new(Species::Cat, 6);
        // 5 keys per second for 12 seconds = 300 keys per minute.
        for _ in 0..60 {
            pet.key_down(b'K' as u32, false);
            pet.update(0.2, None);
        }
        let kpm = pet.speed();
        assert!((280..=320).contains(&kpm), "speed {kpm}");
        assert!(pet.pose().speed > 0);
        assert!(pet.stats().record >= 280);
        // The speed disappears after a pause.
        for _ in 0..60 {
            pet.update(0.1, None);
        }
        assert_eq!(pet.pose().speed, 0);
    }

    #[test]
    fn moods_follow_what_happens() {
        // Fast typing: focused and sweating.
        let mut pet = Pet::new(Species::Cat, 21);
        for _ in 0..14 * 8 {
            pet.key_down(b'J' as u32, false);
            pet.update(0.125, None);
        }
        assert!(pet.pose().focus > 0.8, "focus {}", pet.pose().focus);
        assert!(pet.pose().sweat > 0.5);
        // A pause calms it down.
        for _ in 0..80 {
            pet.update(0.1, None);
        }
        assert_eq!(pet.pose().focus, 0.0);
        assert_eq!(pet.pose().sweat, 0.0);

        // A few Backspaces in a row: worried for a moment.
        let mut pet = Pet::new(Species::Capybara, 22);
        for _ in 0..3 {
            pet.key_down(0x08, false);
            pet.update(0.1, None);
        }
        assert!(pet.pose().worry > 0.5);
    }

    #[test]
    fn particles_for_clicks_and_sleep() {
        let mut pet = Pet::new(Species::Cat, 23);
        pet.click();
        pet.update(0.05, None);
        let hearts = pet
            .pose()
            .fx
            .iter()
            .filter(|f| f.active && f.kind == FxKind::Heart);
        assert_eq!(hearts.count(), 3);

        let mut sleeper = Pet::new(Species::Capybara, 24);
        for _ in 0..1400 {
            sleeper.update(0.1, None);
        }
        assert!(sleeper
            .pose()
            .fx
            .iter()
            .any(|f| f.active && f.kind == FxKind::Zzz));
        // "Z" alone do not keep the fast timer running.
        assert!(!sleeper.is_busy());
    }

    #[test]
    fn key_press_bounces_and_settles() {
        let mut pet = Pet::new(Species::Capybara, 25);
        for _ in 0..30 {
            pet.update(0.1, None);
        }
        pet.key_down(b'A' as u32, false);
        pet.update(0.05, None);
        assert!(pet.pose().bounce < 0.0);
        for _ in 0..40 {
            pet.update(0.1, None);
        }
        assert_eq!(pet.pose().bounce, 0.0);
    }

    #[test]
    fn many_backspaces_get_comforted() {
        let mut pet = Pet::new(Species::Cat, 8);
        for _ in 0..5 {
            pet.key_down(0x08, false);
            pet.update(0.1, None);
        }
        assert_eq!(pet.bubble(), Some(i18n::many_backspaces(Species::Cat)));
    }
}
