# CapyCat 🐾

**Українською** · [English below](#english)

Крихітний повністю український десктопний друкарський улюбленець для Windows 10/11 і macOS. На краю екрана сидить ваш улюбленець: **капібара Капі** (з мандаринкою на голові), **рудий котик Мурко**, **песик Сірко** у жовтій хустинці, **панда Лея** з гілочкою бамбука, **каченя Соня** з волошкою або **свинка Міла** у віночку. Вони б'ють лапками по клавіатурі, коли ви друкуєте, стежать очима за курсором, дрімають, коли ви відійшли, і підбадьорюють українською у бульбашках.

![CapyCat](docs/preview.png)

Ідея та принцип роботи навіяні відкритим проєктом [KuroCat](https://github.com/qianyiai/KuroCat) (MIT). CapyCat написаний з нуля: власний код, власна графіка, інша архітектура.

## Завантаження

Готовий архів лежить на сторінці [Releases](https://github.com/getFrontend/capycat/releases/latest): завантажте `CapyCat.zip`, розпакуйте й запустіть `CapyCat.exe`. Встановлення не потрібне. Програма поки не має цифрового підпису, тому Windows SmartScreen може попередити про невідомого видавця: «Докладніше» → «Усе одно запустити».

### macOS

Завантажте `CapyCat-macOS.zip` з тієї ж сторінки [Releases](https://github.com/getFrontend/capycat/releases/latest). Це універсальна збірка: працює і на Apple Silicon (M1–M4), і на Intel, macOS 10.15 або новіша.

1. Розпакуйте архів і перетягніть `CapyCat.app` у папку «Програми».
2. **Перший запуск.** Програма не підписана платним сертифікатом Apple Developer ID, тому macOS спершу її заблокує («Не вдалося перевірити…»). Відкрийте «Системні параметри» → «Приватність і безпека», прокрутіть донизу й натисніть «Усе одно відкрити» біля CapyCat. Це потрібно зробити один раз. Інший спосіб, у Терміналі: `xattr -dr com.apple.quarantine /Applications/CapyCat.app`.
3. **Дозвіл «Моніторинг введення».** Щоб бачити натискання клавіш в інших програмах, macOS вимагає цей дозвіл. Під час першого запуску тваринка попросить про нього в бульбашці, а в меню з'явиться пункт «Дозволити доступ до клавіатури…». Увімкніть CapyCat у «Приватність і безпека» → «Моніторинг введення». Якщо після цього тваринка не реагує, перезапустіть CapyCat.

Тваринка живе в рядку меню (іконка вгорі праворуч), у Dock її немає. Після оновлення версії дозвіл «Моніторинг введення» іноді доводиться ввімкнути знову, бо без платного підпису macOS вважає нову версію іншою програмою.

Підтримка macOS нова. Якщо щось працює не так, напишіть в [Issues](https://github.com/getFrontend/capycat/issues).

## Можливості

- Прозоре вікно поверх усіх вікон: клікати можна лише по самій тваринці, усе навколо «наскрізне».
- Реалістична клавіатура в перспективі (розкладка 60%), повернута до тваринки. Лапа з того боку, де клавіша, натискає її, а клавіша підсвічується.
- Реакції на окремі клавіші: Enter залишає слід лапки, Ctrl+S приносить «Збережено!», серія Backspace — підтримку, а Caps Lock — круглі очі та «ЧОМУ МИ КРИЧИМО?».
- Швидкість друку (зн/хв) на бортику клавіатури, статистика дня, рекорд швидкості та серія днів поспіль (меню «Статистика…»).
- Поле пароля: тваринка закриває очі лапками, а натискання не рахуються й не анімуються.
- Об'ємний вигляд: м'яке світло зліва згори, тіні від голови й лап, відблиски в очах, рум'янець, пухнасті щічки й пасма шерсті.
- Настрій і емоції: брови, повіки, рот і вуха змінюються. На швидкому друці тваринка зосереджується й висовує язичок, а на дуже швидкому з'являється крапля поту. Після серії Backspace вона хвилюється, а після довгої сесії втомлюється.
- Жвавість: дихання й пружне підстрибування на кожну клавішу, хвіст котика рухається хвилею, мандаринка на голові Капі гойдається. Від погладжування летять сердечка, від рекорду зірочки, а уві сні «Z».
- Очі стежать за курсором, а під час друку дивляться на клавіатуру.
- Дрімає через 2 хвилини без активності, прокидається від першої ж клавіші.
- Репліки у бульбашках українською (з правильними відмінками: 1 клавішу, 2 клавіші, 5 клавіш), нагадування про перерву.
- Лівою кнопкою можна погладити й перетягнути, правою відкривається меню. Є іконка в треї (Windows) або в рядку меню (macOS).
- Розміри: малий, середній, великий; підтримка різного DPI та кількох моніторів.
- Автозапуск разом із системою, пауза «не слухати клавіатуру», автоматичне приховування в повноекранних іграх і презентаціях.

### Настрої та емоції

Капі й Мурко в різних ситуаціях. Угорі Капі: спокій, радість від погладжування, зосередженість на швидкому друці, сон. Унизу Мурко: здивування від Caps Lock, хвилювання після Backspace, зосередженість із язичком, поле пароля.

![Капі й Мурко в різних станах](docs/moods.png)

## Приватність

CapyCat реагує на **факт натискання** клавіші, а не на символи. Програма не записує, не зберігає і не надсилає нічого з того, що ви друкуєте, і не має мережевого коду. Для цього використовується Windows Raw Input, а не хук.

- **Паролі.** Фоновий потік питає Windows через стандартний API доступності (UI Automation `IsPassword`), чи має фокус поле пароля. Чужих вікон програма напряму не чіпає. Поки так, усі натискання відкидаються ще до тваринки й лічильників. Запит робиться лише під час набору або коли змінюється активне вікно, і тільки прапорець «пароль чи ні», без жодного тексту. Перші 1–2 натискання у щойно відкритому полі ще можуть встигнути анімуватися, але й вони ніде не зберігаються. Вимкнути можна в меню.
- **Файли.** `%APPDATA%\CapyCat\config.ini` (налаштування) і `stats.ini` (лише лічильники: кількість натискань, швидкість, серія днів).
- **macOS.** Натискання приходять через системний «перехоплювач подій» Quartz лише для читання (`CGEventTap`, режим listen-only): програма бачить код клавіші, але нічого не змінює й не блокує. Коли фокус у полі пароля, macOS сама вмикає Secure Input і ховає натискання від усіх програм; CapyCat це помічає й закриває очі лапками. Файли лежать у `~/Library/Application Support/CapyCat/`, автозапуск: `~/Library/LaunchAgents/ua.capycat.agent.plist`.

## Збірка

Потрібен [Rust](https://rustup.rs) (stable).

```powershell
cargo run --release          # запустити
cargo test                   # тести ядра, малювання, локалізації
cargo run --example preview  # PNG-прев'ю поз без Windows (папка preview/)
```

Готовий `.exe` і універсальний `CapyCat.app` збирає GitHub Actions (`.github/workflows/build.yml`), без зовнішніх залежностей: розмір `.exe` близько 0,7 МБ. На Mac зібрати `.app` можна командою `sh macos/bundle.sh target/release/capycat 0.4.0 .`.

## Як це влаштовано

| Модуль | Призначення |
| --- | --- |
| `src/pet.rs` | «Мозок»: стан-машина, пози, таймери. Не залежить від ОС і повністю покритий тестами |
| `src/art.rs` | Уся графіка малюється векторними контурами через `tiny-skia`. Жодних спрайтів чи зображень |
| `src/i18n.rs` | Український текст і правила множини |
| `src/config.rs` | Невеликий файл налаштувань `ключ=значення` |
| `src/stats.rs` | Лічильники: сьогодні, рекорд швидкості, серія днів |
| `src/keys.rs` | Переклад кодів клавіш macOS у спільні коди, якими користується «мозок» |
| `src/win/` | Оболонка Windows: прозоре вікно (`UpdateLayeredWindow`), Raw Input, трей, меню, захист паролів |
| `src/mac/` | Оболонка macOS: прозора плаваюча панель (`NSPanel` + Core Animation), `CGEventTap`, рядок меню, Secure Input |

Чому так швидко: без WebView і без GPU; кадри малюються лише під час анімації (60 к/с), у спокої таймер тікає 12 разів на секунду і перемальовує тільки тоді, коли щось справді змінилось. Клавіатура з 60 клавішами малюється один раз і кешується, а в кожному кадрі перемальовуються лише підсвічені клавіші. Графіка й вікно працюють в одному потоці, а перевірка полів пароля працює в окремому легкому потоці.

## Дорожня карта

- Звуки, окреме вікно налаштувань, нові тваринки та аксесуари (вишиванка, віночок).
- Автооновлення та підписаний інсталятор.

## Ліцензія

MIT, див. [LICENSE](LICENSE).

---

## English

A tiny, fully Ukrainian desktop typing pet for Windows 10/11 and macOS. Pick a pet: **Kapi the capybara** wearing a tangerine, **Murko the ginger kitten**, **Sirko the dog** in a yellow bandana, **Leia the panda** with a bamboo sprig, **Sonia the duckling** with a cornflower or **Mila the piglet** in a flower wreath. It sits on your screen, taps the keys when you type, follows your cursor with its eyes, dozes off when you are away and cheers you on in Ukrainian speech bubbles.

The idea is inspired by the open-source [KuroCat](https://github.com/qianyiai/KuroCat) (MIT). CapyCat is written from scratch: its own code, its own artwork, a different architecture.

### Download

Grab `CapyCat.zip` from [Releases](https://github.com/getFrontend/capycat/releases/latest), unzip it and run `CapyCat.exe`; no installation needed. The exe is not code-signed yet, so Windows SmartScreen may warn about an unknown publisher: "More info" → "Run anyway".

**macOS:** download `CapyCat-macOS.zip` from the same page. It is a universal build for Apple Silicon and Intel Macs, macOS 10.15 or later.

1. Unzip it and drag `CapyCat.app` into Applications.
2. **First launch.** The app is not signed with a paid Apple Developer ID, so macOS blocks it at first ("could not verify…"). Open System Settings → Privacy & Security, scroll down and click "Open Anyway" next to CapyCat. You only do this once. Alternatively, in Terminal: `xattr -dr com.apple.quarantine /Applications/CapyCat.app`.
3. **Input Monitoring.** macOS requires this permission to see key presses in other apps. On first launch the pet asks for it in a bubble, and the menu shows "Дозволити доступ до клавіатури…". Turn CapyCat on under Privacy & Security → Input Monitoring, then restart CapyCat if the pet does not react yet.

The pet lives in the menu bar, not in the Dock. After an update you may need to turn Input Monitoring on again, because without a paid signature macOS treats each new version as a different app. macOS support is new: please report problems in [Issues](https://github.com/getFrontend/capycat/issues).

### Features

- Transparent always-on-top window; only the animal itself is clickable, everything around it is click-through.
- A realistic perspective keyboard (60% layout) facing the pet; the paw on the key's side presses it and the key lights up.
- Key reactions: Enter leaves a paw print, Ctrl+S gets "Saved!", a run of Backspace gets comfort, Caps Lock gets wide eyes.
- Live typing speed on the keyboard's front lip, daily stats, speed record and day streak ("Статистика…" menu).
- Password fields: the pet covers its eyes, keystrokes are neither counted nor animated.
- Soft volume: light from the upper left, shadows from the head and paws, glossy eyes, blush, fluffy cheeks and tufts of fur.
- Moods: brows, lids, mouth and ears change. Fast typing makes the pet focused with the tongue out, very fast typing adds a sweat drop. A run of Backspace makes it worried, and a long session makes it tired.
- Liveliness: breathing and a springy bounce on every key, a wave running along the cat's tail, a wobbling tangerine. Petting releases hearts, records release stars, and sleep shows a "Z".
- Eyes follow the cursor, and look at the keyboard while you type.
- Falls asleep after 2 minutes of inactivity, wakes up on the first key.
- Ukrainian speech bubbles with correct plural forms, break reminders.
- Left-click to pet or drag, right-click for the menu. Tray icon on Windows, menu bar item on macOS.
- Three sizes, per-monitor DPI, multi-monitor aware.
- Start at login, a "pause listening" switch, auto-hide during full-screen games and presentations.

#### Moods and emotions

Kapi and Murko in different situations. Top row, Kapi: calm, happy after petting, focused on fast typing, asleep. Bottom row, Murko: startled by Caps Lock, worried after Backspace, focused with the tongue out, password field.

![Kapi and Murko in different moods](docs/moods.png)

### Privacy

CapyCat reacts to the **fact that a key was pressed**, not to characters. Nothing you type is recorded, stored or sent anywhere, and there is no networking code. Input comes from Windows Raw Input, not from a keyboard hook. A background thread asks Windows only whether the focused control is a password field (the UI Automation accessibility API, `IsPassword`), without touching other programs' windows directly; while it is, key events are dropped before they reach the pet or the counters. Settings live in `%APPDATA%\CapyCat\config.ini`, counters in `stats.ini`.

On macOS key events come from a listen-only Quartz event tap (`CGEventTap`), which sees key codes but cannot change or block anything. In password fields macOS turns on Secure Input and hides keystrokes from every app; CapyCat notices it and covers its eyes. Files live in `~/Library/Application Support/CapyCat/`.

### Build

Requires [Rust](https://rustup.rs) (stable).

```powershell
cargo run --release          # run
cargo test                   # core, drawing and localization tests
cargo run --example preview  # render PNG previews of the poses on any OS
```

CI builds a single self-contained `capycat.exe` of roughly 0.7 MB and a universal `CapyCat.app` (`.github/workflows/build.yml`). On a Mac, `sh macos/bundle.sh target/release/capycat 0.4.0 .` bundles a local build.

### Architecture

`pet.rs` is an OS-independent brain (state machine, poses, timers). `art.rs` draws everything as vector paths with `tiny-skia`, so there are no sprite sheets. `win/` is a thin Windows shell: a per-pixel-alpha layered window, Raw Input, tray and menu. `mac/` is the macOS shell: a transparent non-activating `NSPanel` backed by a Core Animation layer, a listen-only event tap and a menu bar item; `keys.rs` maps macOS key codes to the shared ones. No WebView, no GPU; frames are drawn only while something animates, and the 60-key keyboard is drawn once and cached. Drawing runs on one thread, with a small extra thread for the password-field check.

### License

MIT, see [LICENSE](LICENSE).
