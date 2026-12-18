//! Platform independent pet brain: turns key presses, clicks and time into a
//! [`Pose`] that the renderer draws. Nothing here touches the OS, so it is
//! fully unit-testable.

use crate::i18n;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Species {
    Capybara,
    Cat,
}

// ---------------------------------------------------------------------------
// Canvas and keyboard geometry (logical pixels, shared with the renderer)
// ---------------------------------------------------------------------------

pub const CANVAS_W: f32 = 280.0;
pub const CANVAS_H: f32 = 314.0;
/// Head centre in logical canvas coordinates (used for eye tracking).
pub const HEAD_CX: f32 = 140.0;
pub const HEAD_CY: f32 = 158.0;

pub const KB_X: f32 = 40.0;
pub const KB_Y: f32 = 254.0;
pub const KB_W: f32 = 200.0;
pub const KB_H: f32 = 58.0;
pub const KEY_W: f32 = 15.0;
pub const KEY_H: f32 = 9.0;
pub const KEY_PITCH: f32 = 18.0;
pub const ROW_PITCH: f32 = 11.5;
pub const ROW_X0: [f32; 3] = [46.0, 55.0, 64.0];
pub const ROW_Y0: f32 = 261.0;
pub const SPACE_ROW: u8 = 3;
pub const SPACE_X: f32 = 90.0;
pub const SPACE_W: f32 = 100.0;

pub const PAW_REST: [(f32, f32); 2] = [(106.0, 240.0), (174.0, 240.0)];

const ROWS: [&str; 3] = ["QWERTYUIOP", "ASDFGHJKL", "ZXCVBNM"];

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct KeyCell {
    pub row: u8,
    pub col: u8,
}

impl KeyCell {
    /// Left hand types the left half of the keyboard.
    pub fn is_left(self) -> bool {
        self.row != SPACE_ROW && self.col < 5
    }

    /// Centre of the key in logical canvas coordinates.
    pub fn center(self) -> (f32, f32) {
        if self.row == SPACE_ROW {
            return (
                SPACE_X + SPACE_W / 2.0,
                ROW_Y0 + 3.0 * ROW_PITCH + KEY_H / 2.0,
            );
        }
        let x = ROW_X0[self.row as usize] + self.col as f32 * KEY_PITCH + KEY_W / 2.0;
        let y = ROW_Y0 + self.row as f32 * ROW_PITCH + KEY_H / 2.0;
        (x, y)
    }
}

/// Maps a Windows virtual-key code to a cell of the drawn keyboard. Virtual
/// keys do not depend on the active layout, so Ukrainian typing works the same
/// as Latin typing.
pub fn key_cell(vk: u32) -> KeyCell {
    match vk {
        0x41..=0x5A => {
            let ch = vk as u8 as char;
            for (row, letters) in ROWS.iter().enumerate() {
                if let Some(col) = letters.find(ch) {
                    return KeyCell {
                        row: row as u8,
                        col: col as u8,
                    };
                }
            }
            KeyCell { row: 1, col: 4 }
        }
        0x31..=0x39 => KeyCell {
            row: 0,
            col: (vk - 0x31) as u8,
        },
        0x30 => KeyCell { row: 0, col: 9 },
        0x20 => KeyCell {
            row: SPACE_ROW,
            col: 0,
        },
        0x08 => KeyCell { row: 0, col: 9 },
        0x0D => KeyCell { row: 1, col: 8 },
        0x09 => KeyCell { row: 0, col: 0 },
        0x10 | 0xA0 => KeyCell { row: 2, col: 0 },
        0xA1 => KeyCell { row: 2, col: 6 },
        0x11 | 0xA2 | 0xA3 | 0x12 | 0xA4 | 0xA5 | 0x5B | 0x5C => KeyCell {
            row: SPACE_ROW,
            col: 0,
        },
        other => {
            let row = (other % 3) as u8;
            let len = ROWS[row as usize].len() as u32;
            KeyCell {
                row,
                col: ((other / 3) % len) as u8,
            }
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
        }
    }
}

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

    pub fn total_keys(&self) -> u64 {
        self.total_keys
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
    pub fn key_down(&mut self, vk: u32) {
        if self.paused {
            return;
        }
        let was_asleep = self.sleep > 0.5;
        let was_away = self.idle > 20.0;
        self.idle = 0.0;
        self.drowsy_said = false;
        self.sleep_said = false;
        self.energy = (self.energy + 0.18).min(1.0);
        self.kick = 1.0;
        self.total_keys += 1;
        self.busy = true;

        let cell = key_cell(vk);
        let left = if cell.row == SPACE_ROW {
            self.space_toggle = !self.space_toggle;
            self.space_toggle
        } else {
            cell.is_left()
        };
        let i = if left { 0 } else { 1 };
        let (cx, cy) = cell.center();
        let paw = &mut self.paws[i];
        paw.target = (cx, cy - 4.0);
        paw.press = 1.0;
        paw.hold = 0.35;

        self.lit[self.lit_next] = LitKey {
            row: cell.row,
            col: cell.col,
            glow: 1.0,
        };
        self.lit_next = (self.lit_next + 1) % self.lit.len();

        if was_asleep || was_away {
            let line = i18n::welcome_back(self.species).to_string();
            self.say(line, 3.0);
        } else if self.total_keys % 500 == 0 {
            self.happy = self.happy.max(0.8);
            let line = i18n::milestone(self.species, self.total_keys);
            self.say(line, 3.5);
        }
    }

    pub fn click(&mut self) {
        self.happy = 1.0;
        self.idle = 0.0;
        self.busy = true;
        self.ear_in = 0.0;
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
            if p.hold <= 0.0 {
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
        };
        let breath = (self.t * std::f32::consts::TAU / breath_period).sin();
        let sleepy_droop = self.sleep * 7.0;
        let sway = (self.t * 6.0).sin() * self.energy * 1.2;
        let tail = tail_amp
            * ((self.t * 2.2).sin() * 10.0
                + (self.t * 9.0).sin() * self.energy * 9.0
                + self.happy * 8.0 * (self.t * 14.0).sin());
        let pose = Pose {
            breath: q(breath, 0.125),
            blink: q(blink, 0.1),
            look: (q(self.look.0, 0.02), q(self.look.1, 0.02)),
            roll: q(self.look.0 * 3.0 + sway + self.sleep * 5.0, 0.25),
            head_dy: q(self.kick * 1.6 + sleepy_droop + breath * 0.9, 0.25),
            paws: [0, 1].map(|i| Paw {
                x: q(self.paws[i].pos.0, 0.25),
                y: q(self.paws[i].pos.1, 0.25),
                press: q(self.paws[i].press, 0.1),
            }),
            tail: q(tail, 2.0),
            ears: [q(ears[0], 1.0), q(ears[1], 1.0)],
            happy: q(self.happy, 0.05),
            sleep: q(self.sleep, 0.05),
            lit: self.lit.map(|l| LitKey {
                glow: q(l.glow, 0.1),
                ..l
            }),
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
            || self.kick > 0.0;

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
    fn letters_map_to_expected_hands() {
        let a = key_cell(b'A' as u32);
        assert!(a.is_left());
        assert_eq!((a.row, a.col), (1, 0));
        let l = key_cell(b'L' as u32);
        assert!(!l.is_left());
        let t = key_cell(b'T' as u32);
        assert!(t.is_left());
        let y = key_cell(b'Y' as u32);
        assert!(!y.is_left());
    }

    #[test]
    fn every_virtual_key_maps_inside_the_board() {
        for vk in 0..=255u32 {
            let c = key_cell(vk);
            let (x, y) = c.center();
            assert!(x > KB_X && x < KB_X + KB_W, "vk {vk} x {x}");
            assert!(y > KB_Y && y < KB_Y + KB_H, "vk {vk} y {y}");
        }
    }

    #[test]
    fn typing_moves_the_right_paw() {
        let mut pet = Pet::new(Species::Cat, 7);
        let rest = pet.pose().paws[1].x;
        pet.key_down(b'L' as u32);
        for _ in 0..10 {
            pet.update(1.0 / 60.0, None);
        }
        assert!(pet.pose().paws[1].x != rest);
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
        pet.key_down(b'A' as u32);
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
            pet.key_down(b'F' as u32);
            pet.update(0.01, None);
        }
        let text = pet.bubble().unwrap_or("").to_string();
        assert!(text.contains("500 клавіш"), "got {text:?}");
    }

    #[test]
    fn paused_pet_ignores_keys() {
        let mut pet = Pet::new(Species::Cat, 9);
        pet.set_paused(true);
        pet.key_down(b'A' as u32);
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
}
