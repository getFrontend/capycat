//! Ukrainian UI strings, speech bubble phrases and plural helpers.
//!
//! The app ships in one language only, so a plain module is enough: no
//! catalogs, no runtime parsing, no extra dependencies.

use crate::pet::Species;

pub const APP_NAME: &str = "CapyCat";

// Tray / context menu
pub const MENU_CAPYBARA: &str = "Капібара Капі";
pub const MENU_CAT: &str = "Рудий котик Мурко";
pub const MENU_PET: &str = "Тваринка";

/// Menu name of every pet.
pub fn pet_name(species: Species) -> &'static str {
    match species {
        Species::Capybara => MENU_CAPYBARA,
        Species::Cat => MENU_CAT,
        Species::Dog => "Песик Сірко",
        Species::Panda => "Панда Лея",
        Species::Duck => "Каченя Соня",
        Species::Pig => "Свинка Міла",
    }
}
pub const MENU_SIZE: &str = "Розмір";
pub const MENU_SIZE_SMALL: &str = "Малий";
pub const MENU_SIZE_MEDIUM: &str = "Середній";
pub const MENU_SIZE_LARGE: &str = "Великий";
pub const MENU_BUBBLES: &str = "Репліки у бульбашках";
pub const MENU_ACCESSORY: &str = "Мандаринка на голові (капібара)";
pub const MENU_AUTOSTART: &str = "Запускати разом із Windows";
pub const MENU_GUARD: &str = "Закривати очі на полях пароля";
pub const MENU_PAUSE: &str = "Пауза (не слухати клавіатуру)";
pub const MENU_SHOW: &str = "Показати";
pub const MENU_HIDE: &str = "Сховати";
pub const MENU_STATS: &str = "Статистика…";
pub const MENU_ABOUT: &str = "Про CapyCat…";
pub const MENU_QUIT: &str = "Вийти";

pub const MENU_AUTOSTART_MAC: &str = "Запускати під час входу в macOS";
pub const MENU_PERMISSION: &str = "Дозволити доступ до клавіатури…";
pub const BUTTON_OK: &str = "Гаразд";
pub const BUTTON_GITHUB: &str = "Відкрити GitHub";
/// Bubble shown on macOS until Input Monitoring is allowed.
pub const NEED_PERMISSION: &str =
    "Дозволь «Моніторинг введення» в Налаштуваннях — і я друкуватиму з тобою!";

pub const ABOUT_TITLE: &str = "Про CapyCat";
pub const REPO_URL: &str = "https://github.com/getFrontend/capycat";

/// Text of the "About" box. It ends with a question: "Yes" opens the
/// project page in the browser.
pub fn about_text() -> String {
    format!(
        "CapyCat {version} — крихітний український друкарський улюбленець.\n\n\
Капібара Капі та рудий котик Мурко стежать за вашим набором, але ніколи не \
записують і не надсилають, що саме ви друкуєте: лічильник бачить лише факт \
натискання клавіші.\n\n\
Лівою кнопкою можна погладити й перетягнути, правою — відкрити меню.\n\n\
Відкритий код (MIT): {REPO_URL}\n\n\
Відкрити сторінку проєкту на GitHub?",
        version = env!("CARGO_PKG_VERSION"),
    )
}

/// Tray tooltip, e.g. "CapyCat — сьогодні 1 234 клавіші".
pub fn tooltip(today_keys: u64, paused: bool) -> String {
    if paused {
        return format!("{APP_NAME} — на паузі");
    }
    format!("{APP_NAME} — сьогодні {}", count_keys(today_keys))
}

/// Typing speed label on the keyboard, keys per minute.
pub fn speed_label(kpm: u32) -> String {
    format!("{kpm} зн/хв")
}

pub const STATS_TITLE: &str = "Статистика CapyCat";

pub fn stats_text(s: &crate::stats::Stats) -> String {
    let days = plural_uk(s.streak as u64, "день", "дні", "днів");
    format!(
        "Сьогодні: {}\nНайкраща швидкість сьогодні: {}\nРекорд швидкості: {}\n\
         Серія: {} {days} поспіль\nУсього: {}\n\n\
         Рахуються лише натискання, а не текст.",
        count_keys(s.today_keys),
        speed_label(s.today_best),
        speed_label(s.record),
        s.streak,
        count_keys(s.total_keys),
    )
}

pub fn new_record(species: Species, kpm: u32) -> String {
    match species {
        Species::Capybara => format!(
            "Новий рекорд: {}! Без поспіху, але швидко.",
            speed_label(kpm)
        ),
        Species::Cat => format!("Новий рекорд: {}! Я в захваті!", speed_label(kpm)),
        Species::Dog => format!(
            "Гав! Новий рекорд: {}! Біжиш швидше за мене!",
            speed_label(kpm)
        ),
        Species::Panda => format!("Новий рекорд: {}. Навіть я здивована!", speed_label(kpm)),
        Species::Duck => format!("Кря! Новий рекорд: {}! Летиш!", speed_label(kpm)),
        Species::Pig => format!("Хрю! Новий рекорд: {}! Ура!", speed_label(kpm)),
    }
}

pub fn saved(species: Species) -> &'static str {
    match species {
        Species::Capybara => "Збережено. Можна видихнути.",
        Species::Cat => "Збережено! Молодець!",
        Species::Dog => "Збережено! Закопав у надійному місці.",
        Species::Panda => "Збережено. Можна жувати бамбук.",
        Species::Duck => "Кря! Збережено!",
        Species::Pig => "Збережено! Хрю-ура!",
    }
}

pub fn many_backspaces(species: Species) -> &'static str {
    match species {
        Species::Capybara => "Ой. Нічого, з ким не буває.",
        Species::Cat => "Стирай-стирай, я нікому не скажу!",
        Species::Dog => "Нічого, гав! Пробуй ще!",
        Species::Panda => "Повільно й спокійно. Усе вийде.",
        Species::Duck => "Кря, буває! Стирай сміливо.",
        Species::Pig => "Хрю, нічого страшного!",
    }
}

pub fn caps_lock(species: Species) -> &'static str {
    match species {
        Species::Capybara => "ЧОМУ МИ КРИЧИМО?",
        Species::Cat => "НЯВ! ЧОГО ТАК ГОЛОСНО?!",
        Species::Dog => "ГАВ! ЧОГО КРИЧИМО?!",
        Species::Panda => "ОЙ! ЧОМУ ТАК ГОЛОСНО?",
        Species::Duck => "КРЯ! НАВІЩО КРИЧАТИ?!",
        Species::Pig => "ХРЮ! ТИХІШЕ!",
    }
}

pub fn privacy(species: Species) -> &'static str {
    match species {
        Species::Capybara => "Пароль? Я не дивлюсь.",
        Species::Cat => "Пароль? Заплющую очі!",
        Species::Dog => "Пароль? Не дивлюсь, чесне собаче!",
        Species::Panda => "Пароль? Закриваю очі лапками.",
        Species::Duck => "Пароль? Ховаю очі під крильцями!",
        Species::Pig => "Пароль? Хрю, не дивлюсь!",
    }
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
        Species::Dog => "Гав! Я Сірко. Друкуй, а я постережу!",
        Species::Panda => "Привіт! Я Лея. Друкуймо без поспіху.",
        Species::Duck => "Кря! Я Соня. Полетіли друкувати!",
        Species::Pig => "Хрю! Я Міла. Друкуй, а я порадію!",
    }
}

pub fn welcome_back(species: Species) -> &'static str {
    match species {
        Species::Capybara => "О, ти повернувся. Все гаразд.",
        Species::Cat => "Мур-р! Нарешті ти тут!",
        Species::Dog => "Гав-гав! Ти тут! Я так чекав!",
        Species::Panda => "О, ти тут. А я якраз доїла бамбук.",
        Species::Duck => "Кря! Нарешті! Я скучила!",
        Species::Pig => "Хрю-хрю! З поверненням!",
    }
}

pub fn sleepy(species: Species) -> &'static str {
    match species {
        Species::Capybara => "Хррр… тихенько сплю…",
        Species::Cat => "Мур-р… сплю…",
        Species::Dog => "Хррр… сниться кісточка…",
        Species::Panda => "Хррр… бамбуковий сон…",
        Species::Duck => "Кря… сплю…",
        Species::Pig => "Хрю… сниться тепла калюжка…",
    }
}

pub fn drowsy(species: Species) -> &'static str {
    match species {
        Species::Capybara => "Може, час на чай?",
        Species::Cat => "Не дрімай там, друкарю!",
        Species::Dog => "Може, прогуляємось?",
        Species::Panda => "Час на бамбукову перерву?",
        Species::Duck => "Кря? Ти тут?",
        Species::Pig => "Може, перекусимо?",
    }
}

pub fn break_reminder(species: Species) -> &'static str {
    match species {
        Species::Capybara => "Ти давно друкуєш. Розімни плечі, я нікуди не втечу.",
        Species::Cat => "Годі друкувати! Розімнись, а потім погладиш мене.",
        Species::Dog => "Ти довго друкуєш. Ходімо на прогулянку, хоч до вікна!",
        Species::Panda => "Ти давно друкуєш. Потягнись, як панда на гілці.",
        Species::Duck => "Кря! Перерва! Помахай руками, як крильцями.",
        Species::Pig => "Досить друкувати! Відпочинь, а я посторожу клавіатуру.",
    }
}

pub fn milestone(species: Species, n: u64) -> String {
    let keys = count_keys(n);
    match species {
        Species::Capybara => format!("Вже {keys}. Спокійно й упевнено!"),
        Species::Cat => format!("Ого, {keys}! Ти справжній майстер!"),
        Species::Dog => format!("Гав! Уже {keys}! Ти найкращий!"),
        Species::Panda => format!("Уже {keys}. Повільно, але впевнено."),
        Species::Duck => format!("Кря-кря! {keys}! Летимо далі!"),
        Species::Pig => format!("Хрю! Уже {keys}! Ти зірка!"),
    }
}

pub fn paused_note(species: Species) -> &'static str {
    match species {
        Species::Capybara => "Пауза. Я нічого не бачу.",
        Species::Cat => "Пауза. Я заплющив очі.",
        Species::Dog => "Пауза. Сиджу й не підглядаю.",
        Species::Panda => "Пауза. Я заплющила очі.",
        Species::Duck => "Пауза. Сховала дзьобик під крило.",
        Species::Pig => "Пауза. Я нічого не бачу.",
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

const CLICK_DOG: [&str; 4] = [
    "Гав! Ще погладь!",
    "Хвіст сам виляє!",
    "Ти мій найкращий друг!",
    "Почухай за вушком!",
];

const CLICK_PANDA: [&str; 4] = [
    "Обійми панду!",
    "М'якенька, правда?",
    "Бамбук будеш?",
    "Ще трішечки погладь.",
];

const CLICK_DUCK: [&str; 4] = ["Кря-кря!", "Лоскотно!", "Я пухнаста!", "Кря! Ще!"];

const CLICK_PIG: [&str; 4] = [
    "Хрю-хрю!",
    "Я рожевенька й щаслива!",
    "Ще погладь, будь ласка!",
    "Хрю! Як приємно!",
];

pub fn click_line(species: Species, pick: usize) -> &'static str {
    let lines: &[&'static str] = match species {
        Species::Capybara => &CLICK_CAPY,
        Species::Cat => &CLICK_CAT,
        Species::Dog => &CLICK_DOG,
        Species::Panda => &CLICK_PANDA,
        Species::Duck => &CLICK_DUCK,
        Species::Pig => &CLICK_PIG,
    };
    lines[pick % lines.len()]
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
    fn stats_text_has_plurals() {
        let s = crate::stats::Stats {
            today_keys: 21,
            streak: 3,
            total_keys: 1000,
            ..Default::default()
        };
        let t = stats_text(&s);
        assert!(t.contains("21 клавішу"));
        assert!(t.contains("3 дні поспіль"));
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

    #[test]
    fn about_links_to_the_repository() {
        let text = about_text();
        assert!(text.contains(REPO_URL));
        assert!(text.contains(env!("CARGO_PKG_VERSION")));
    }

    #[test]
    fn every_pet_can_talk() {
        for species in Species::ALL {
            assert!(!pet_name(species).is_empty());
            for line in [
                greeting(species),
                welcome_back(species),
                sleepy(species),
                drowsy(species),
                break_reminder(species),
                paused_note(species),
                saved(species),
                many_backspaces(species),
                caps_lock(species),
                privacy(species),
                click_line(species, 7),
            ] {
                assert!(!line.is_empty(), "{species:?}");
            }
            assert!(milestone(species, 500).contains("500"));
            assert!(new_record(species, 300).contains("300"));
        }
    }
}
