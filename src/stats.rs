//! Typing statistics: keys today, best speed today, all-time record and the
//! streak of consecutive days with typing. Only counters are kept, never what
//! was typed.

/// A calendar day encoded as `yyyymmdd`, e.g. 20261218.
pub type Day = u32;

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Stats {
    pub day: Day,
    pub today_keys: u64,
    /// Best speed today, keys per minute.
    pub today_best: u32,
    /// All-time best speed, keys per minute.
    pub record: u32,
    /// Consecutive days with at least one key, including today if typed.
    pub streak: u32,
    pub last_typed_day: Day,
    pub total_keys: u64,
}

/// Days since 1970-01-01 for a `yyyymmdd` value (proleptic Gregorian).
pub fn day_number(day: Day) -> i64 {
    let y = (day / 10000) as i64;
    let m = ((day / 100) % 100) as i64;
    let d = (day % 100) as i64;
    // Howard Hinnant's days_from_civil.
    let y = if m <= 2 { y - 1 } else { y };
    let era = if y >= 0 { y } else { y - 399 } / 400;
    let yoe = y - era * 400;
    let mp = (m + 9) % 12;
    let doy = (153 * mp + 2) / 5 + d - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era * 146097 + doe - 719468
}

impl Stats {
    /// Moves to a new calendar day, resetting the daily counters.
    pub fn roll_to(&mut self, day: Day) {
        if day == self.day || day == 0 {
            return;
        }
        self.day = day;
        self.today_keys = 0;
        self.today_best = 0;
        // A streak survives only if yesterday had typing.
        if self.last_typed_day != 0 && day_number(day) - day_number(self.last_typed_day) > 1 {
            self.streak = 0;
        }
    }

    pub fn add_key(&mut self) {
        if self.today_keys == 0 && self.day != 0 && self.last_typed_day != self.day {
            let gap = if self.last_typed_day == 0 {
                i64::MAX
            } else {
                day_number(self.day) - day_number(self.last_typed_day)
            };
            self.streak = if gap == 1 { self.streak + 1 } else { 1 };
            self.last_typed_day = self.day;
        }
        self.today_keys += 1;
        self.total_keys += 1;
    }

    /// Records a measured speed. Returns true when it is a new all-time record.
    pub fn offer_speed(&mut self, kpm: u32) -> bool {
        self.today_best = self.today_best.max(kpm);
        if kpm > self.record {
            let first = self.record == 0;
            self.record = kpm;
            return !first;
        }
        false
    }

    pub fn parse(text: &str) -> Stats {
        let mut s = Stats::default();
        for line in text.lines() {
            let Some((k, v)) = line.split_once('=') else {
                continue;
            };
            let v = v.trim();
            match k.trim() {
                "day" => s.day = v.parse().unwrap_or(0),
                "today_keys" => s.today_keys = v.parse().unwrap_or(0),
                "today_best" => s.today_best = v.parse().unwrap_or(0),
                "record" => s.record = v.parse().unwrap_or(0),
                "streak" => s.streak = v.parse().unwrap_or(0),
                "last_typed_day" => s.last_typed_day = v.parse().unwrap_or(0),
                "total_keys" => s.total_keys = v.parse().unwrap_or(0),
                _ => {}
            }
        }
        s
    }

    pub fn serialize(&self) -> String {
        format!(
            "# CapyCat statistics (counters only)\nday={}\ntoday_keys={}\ntoday_best={}\nrecord={}\nstreak={}\nlast_typed_day={}\ntotal_keys={}\n",
            self.day, self.today_keys, self.today_best, self.record, self.streak, self.last_typed_day, self.total_keys
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn day_numbers() {
        assert_eq!(day_number(19700101), 0);
        assert_eq!(day_number(20000301) - day_number(20000228), 2); // leap year
        assert_eq!(day_number(20270101) - day_number(20261231), 1);
    }

    #[test]
    fn streak_counts_consecutive_days() {
        let mut s = Stats::default();
        s.roll_to(20261218);
        s.add_key();
        assert_eq!(s.streak, 1);
        s.roll_to(20261219);
        s.add_key();
        s.add_key();
        assert_eq!(s.streak, 2);
        assert_eq!(s.today_keys, 2);
        assert_eq!(s.total_keys, 3);
        // A day off breaks the streak.
        s.roll_to(20261221);
        assert_eq!(s.streak, 0);
        s.add_key();
        assert_eq!(s.streak, 1);
    }

    #[test]
    fn new_year_keeps_streak() {
        let mut s = Stats::default();
        s.roll_to(20261231);
        s.add_key();
        s.roll_to(20270101);
        s.add_key();
        assert_eq!(s.streak, 2);
    }

    #[test]
    fn records() {
        let mut s = Stats::default();
        assert!(!s.offer_speed(120)); // the very first measurement is not a "new record"
        assert!(!s.offer_speed(100));
        assert!(s.offer_speed(150));
        assert_eq!(s.record, 150);
        assert_eq!(s.today_best, 150);
    }

    #[test]
    fn roundtrip() {
        let s = Stats {
            day: 20261218,
            today_keys: 5,
            today_best: 200,
            record: 310,
            streak: 4,
            last_typed_day: 20261218,
            total_keys: 99999,
        };
        assert_eq!(Stats::parse(&s.serialize()), s);
    }
}
