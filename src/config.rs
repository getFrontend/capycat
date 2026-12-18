//! Tiny `key=value` settings file. No serde: the format is four lines long.

use crate::pet::Species;

#[derive(Clone, Debug, PartialEq)]
pub struct Config {
    pub species: Species,
    /// Pet size in percent of the base size: 75, 100 or 150.
    pub scale_pct: u32,
    pub bubbles: bool,
    /// Tangerine on the capybara's head.
    pub tangerine: bool,
    /// Cover the eyes and ignore keys while a password field has focus.
    pub password_guard: bool,
    pub x: Option<i32>,
    pub y: Option<i32>,
}

impl Default for Config {
    fn default() -> Self {
        Config {
            species: Species::Capybara,
            scale_pct: 100,
            bubbles: true,
            tangerine: true,
            password_guard: true,
            x: None,
            y: None,
        }
    }
}

impl Config {
    pub fn parse(text: &str) -> Config {
        let mut cfg = Config::default();
        for line in text.lines() {
            let line = line.trim();
            if line.is_empty() || line.starts_with('#') {
                continue;
            }
            let Some((k, v)) = line.split_once('=') else {
                continue;
            };
            let (k, v) = (k.trim(), v.trim());
            match k {
                "species" => {
                    cfg.species = Species::from_key(v).unwrap_or(Species::Capybara);
                }
                "scale" => {
                    if let Ok(n) = v.parse::<u32>() {
                        cfg.scale_pct = match n {
                            0..=87 => 75,
                            88..=124 => 100,
                            _ => 150,
                        };
                    }
                }
                "bubbles" => cfg.bubbles = v != "false",
                "tangerine" => cfg.tangerine = v != "false",
                "password_guard" => cfg.password_guard = v != "false",
                "x" => cfg.x = v.parse().ok(),
                "y" => cfg.y = v.parse().ok(),
                _ => {}
            }
        }
        cfg
    }

    pub fn serialize(&self) -> String {
        let mut s = String::new();
        s.push_str("# CapyCat settings\n");
        s.push_str(&format!("species={}\n", self.species.key()));
        s.push_str(&format!("scale={}\n", self.scale_pct));
        s.push_str(&format!("bubbles={}\n", self.bubbles));
        s.push_str(&format!("tangerine={}\n", self.tangerine));
        s.push_str(&format!("password_guard={}\n", self.password_guard));
        if let (Some(x), Some(y)) = (self.x, self.y) {
            s.push_str(&format!("x={x}\ny={y}\n"));
        }
        s
    }

    pub fn scale(&self) -> f32 {
        self.scale_pct as f32 / 100.0
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn roundtrip() {
        let cfg = Config {
            species: Species::Cat,
            scale_pct: 150,
            bubbles: false,
            tangerine: false,
            password_guard: false,
            x: Some(-20),
            y: Some(400),
        };
        assert_eq!(Config::parse(&cfg.serialize()), cfg);
    }

    #[test]
    fn garbage_gives_defaults() {
        assert_eq!(Config::parse("hello\n===\nscale=abc"), Config::default());
    }

    #[test]
    fn scale_is_snapped() {
        assert_eq!(Config::parse("scale=60").scale_pct, 75);
        assert_eq!(Config::parse("scale=110").scale_pct, 100);
        assert_eq!(Config::parse("scale=999").scale_pct, 150);
    }

    #[test]
    fn every_species_survives_a_roundtrip() {
        for species in Species::ALL {
            let cfg = Config {
                species,
                ..Config::default()
            };
            assert_eq!(Config::parse(&cfg.serialize()).species, species);
        }
    }
}
