//! Ukrainian UI strings, speech bubble phrases and plural helpers.
//!
//! The app ships in one language only, so a plain module is enough: no
//! catalogs, no runtime parsing, no extra dependencies.

use crate::pet::Species;

pub const APP_NAME: &str = "CapyCat";

// Tray / context menu
pub const MENU_CAPYBARA: &str = "Капібара Капі";
pub const MENU_CAT: &str = "Рудий котик Мурко";
pub const MENU_SIZE: &str = "Розмір";
pub const MENU_SIZE_SMALL: &str = "Малий";
pub const MENU_SIZE_MEDIUM: &str = "Середній";
pub const MENU_SIZE_LARGE: &str = "Великий";
pub const MENU_BUBBLES: &str = "Репліки у бульбашках";
pub const MENU_ACCESSORY: &str = "Мандаринка на голові (капібара)";
pub const MENU_AUTOSTART: &str = "Запускати разом із Windows";
pub const MENU_PAUSE: &str = "Пауза (не слухати клавіатуру)";
pub const MENU_SHOW: &str = "Показати";
pub const MENU_HIDE: &str = "Сховати";
pub const MENU_ABOUT: &str = "Про CapyCat…";
pub const MENU_QUIT: &str = "Вийти";

pub const ABOUT_TITLE: &str = "Про CapyCat";
pub const ABOUT_TEXT: &str = "CapyCat — крихітний український друкарський улюбленець.\n\n\
Капібара Капі та рудий котик Мурко стежать за вашим набором, але ніколи не \
записують і не надсилають, що саме ви друкуєте: лічильник бачить лише факт \
натискання клавіші.\n\n\
Лівою кнопкою можна погладити й перетягнути, правою — відкрити меню.\n\
Код відкритий (MIT).";

/// Tray tooltip, e.g. "CapyCat — сьогодні 1 234 клавіші".
pub fn tooltip(total_keys: u64, paused: bool) -> String {
    if paused {
        return format!("{APP_NAME} — на паузі");
    }
    format!("{APP_NAME} — натиснуто {}", count_keys(total_keys))
}

/// "1 клавіша", "2 клавіші", "5 клавіш".
pub fn count_keys(n: u64) -> String {
    format!(
        "{} {}",
        group_thousands(n),
        plural_uk(n, "клавішу", "клавіші", "клавіш")
    )
}

/// Ukrainian plural rule (CLDR `uk`): one / few / many for integers.
pub fn plural_uk<'a>(n: u64, one: &'a str, few: &'a str, many: &'a str) -> &'a str {
    let m10 = n % 10;
    let m100 = n % 100;
    if m10 == 1 && m100 != 11 {
        one
    } else if (2..=4).contains(&m10) && !(12..=14).contains(&m100) {
        few
    } else {
        many
    }
}

/// Groups digits with a thin no-break space: 1234567 -> "1 234 567".
pub fn group_thousands(n: u64) -> String {
    let digits = n.to_string();
    let mut out = String::with_capacity(digits.len() + digits.len() / 3);
    for (i, ch) in digits.chars().enumerate() {
        if i > 0 && (digits.len() - i) % 3 == 0 {
            out.push('\u{202F}');
        }
        out.push(ch);
    }
    out
}

pub fn greeting(species: Species) -> &'static str {
    match species {
        Species::Capybara => "Привіт! Я Капі. Пиши, а я поруч.",
        Species::Cat => "Няв! Я Мурко. Друкуй, я стежу!",
    }
}

pub fn welcome_back(species: Species) -> &'static str {
    match species {
        Species::Capybara => "О, ти повернувся. Все гаразд.",
        Species::Cat => "Мур-р! Нарешті ти тут!",
    }
}

pub fn sleepy(species: Species) -> &'static str {
    match species {
        Species::Capybara => "Хррр… тихенько сплю…",
        Species::Cat => "Мур-р… сплю…",
    }
}

pub fn drowsy(species: Species) -> &'static str {
    match species {
        Species::Capybara => "Може, час на чай?",
        Species::Cat => "Не дрімай там, друкарю!",
    }
}

pub fn break_reminder(species: Species) -> &'static str {
    match species {
        Species::Capybara => "Ти давно друкуєш. Розімни плечі, я нікуди не втечу.",
        Species::Cat => "Годі друкувати! Розімнись, а потім погладиш мене.",
    }
}

pub fn milestone(species: Species, n: u64) -> String {
    let keys = count_keys(n);
    match species {
        Species::Capybara => format!("Вже {keys}. Спокійно й упевнено!"),
        Species::Cat => format!("Ого, {keys}! Ти справжній майстер!"),
    }
}

pub fn paused_note(species: Species) -> &'static str {
    match species {
        Species::Capybara => "Пауза. Я нічого не бачу.",
        Species::Cat => "Пауза. Я заплющив очі.",
    }
}

const CLICK_CAPY: [&str; 5] = [
    "Хрум-хрум… приємно.",
    "Мандаринка — це життя.",
    "Дякую за пестощі.",
    "Усе буде добре.",
    "Ще трішки, будь ласка.",
];

const CLICK_CAT: [&str; 5] = [
    "Мур-мур-мур!",
    "Няв! Лоскотно!",
    "Ще, ще, ще!",
    "Я найкращий котик, правда?",
    "Тільки не за хвіст!",
];

pub fn click_line(species: Species, pick: usize) -> &'static str {
    match species {
        Species::Capybara => CLICK_CAPY[pick % CLICK_CAPY.len()],
        Species::Cat => CLICK_CAT[pick % CLICK_CAT.len()],
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn plural_forms() {
        let f = |n| plural_uk(n, "one", "few", "many");
        assert_eq!(f(0), "many");
        assert_eq!(f(1), "one");
        assert_eq!(f(2), "few");
        assert_eq!(f(4), "few");
        assert_eq!(f(5), "many");
        assert_eq!(f(11), "many");
        assert_eq!(f(12), "many");
        assert_eq!(f(14), "many");
        assert_eq!(f(21), "one");
        assert_eq!(f(22), "few");
        assert_eq!(f(100), "many");
        assert_eq!(f(101), "one");
        assert_eq!(f(111), "many");
        assert_eq!(f(1002), "few");
    }

    #[test]
    fn keys_text() {
        assert_eq!(count_keys(1), "1 клавішу");
        assert_eq!(count_keys(3), "3 клавіші");
        assert_eq!(count_keys(25), "25 клавіш");
        assert_eq!(count_keys(1234), "1\u{202F}234 клавіші");
    }

    #[test]
    fn thousands() {
        assert_eq!(group_thousands(7), "7");
        assert_eq!(group_thousands(1000), "1\u{202F}000");
        assert_eq!(group_thousands(1234567), "1\u{202F}234\u{202F}567");
    }
}
