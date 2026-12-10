# Документация модуля `BarricadeApp` (`app.rs` + `css_loader.rs` + `flags/`)

Модуль инкапсулирует жизненный цикл GTK-приложений экосистемы **Barricade**, автоматическую горячую перезагрузку стилей CSS/конфига (`StyleWatcher`), разбор CLI-флагов (`flags`), работу с `gtk-layer-shell`, позиционирование окон (`Anchor`), плавающий режим панели (`PanelFloatConfig`) и сопоставление физических мониторов (`gdk::Monitor`) с конфигурацией `displays` из `config.bst`.

## 1. Структура модуля

* **`css_loader.rs` (`StyleWatcher`)** — следит за временем модификации (`mtime`) файла `~/.config/barricade/config.bst` и указанного в нём CSS-файла (`stylesheet`). При изменении перечитывает конфиг и перезагружает стили в единый `CssProvider` без утечек.

* **`flags/` (`panel.rs`, `popup.rs`, `deadless_popup.rs`)** — парсеры аргументов командной строки на базе `clap`, вызываемые внутри `BarricadeApp` (подробнее см. в [flags.md](./flags/flags.md)).

* **`app.rs` (`BarricadeApp`, `AppType`, `Anchor`, `PanelFloatConfig`)** — обёртка над `gtk::Application`, которая настраивает флаги приложения, поведение окон, плавающий режим панели, время жизни всплывающих окон, слой (`gtk_layer_shell::Layer`), якоря (`Anchor`), отступы (`margin`) и привязку к дисплеям.

## 2. Основные типы и перечисления

### `AppType` — режим работы приложения

Определяет, как приложение стартует, обрабатывает аргументы командной строки и управляет окнами:

| Вариант | Назначение | Флаги `gtk::Application` | Поведение процесса |
| :--- | :--- | :--- | :--- |
| `AppType::Panel` | Постоянная или плавающая панель (статус-бар) на мониторах | Стандартные (`FLAGS_NONE`) | Создаёт окна на мониторах; при запуске с `-u` / `--update` (`flags::panel::parse_env()`) перестраивает окна (через `app.activate()` для уже запущенного процесса или через `run_with_args` при холодном старте). |
| `AppType::Popup` | Всплывающее меню (звук, сеть и т.д.) | `HANDLES_COMMAND_LINE` | Работает как toggle по флагу `-s` / `--switch` (`flags::popup::parse`): при повторном вызове закрывает окно с анимацией `Revealer` и завершает процесс. |
| `AppType::DeadlessPopup` | Фоновый демон + постоянные окна + попап (уведомления/календарь) | `HANDLES_COMMAND_LINE` + `app.hold()` | Не завершается при закрытии окон, держит фоновый `backend`, рисует постоянные окна на мониторах; по флагам в `command_line` (`flags::deadless_popup::parse`) пересобирает окна мониторов (`-u` / `--update`) и переключает попап (`-s` / `--switch`). |

### `Anchor` — позиционирование окна

Задаёт края привязки (`gtk_layer_shell::Edge`), отступы (`margin`) и резервирование места (`exclusive_zone`):

* **На весь экран:**

  * `Anchor::Fulscreen` — привязка ко всем четырём краям (без `exclusive_zone` и `margin`).

* **На всю ширину / высоту (с `exclusive_zone` и `margin`):**

  * `Anchor::TopFulscreen` — верхний край + левый + правый.

  * `Anchor::BottomFulscreen` — нижний край + левый + правый.

  * `Anchor::LeftFulscreen` — левый край + верхний + нижний.

  * `Anchor::RightFulscreen` — правый край + верхний + нижний.

* **По центру стороны (с `exclusive_zone` и `margin`):**

  * `Anchor::Top`, `Anchor::Bottom`, `Anchor::Left`, `Anchor::Right`.

* **По углам (с `exclusive_zone` и `margin`):**

  * `Anchor::TopLet` (верхний левый угол), `Anchor::TopRight` (верхний правый угол), `Anchor::BottomLeft` (нижний левый угол), `Anchor::BottomRight` (нижний правый угол).

Метод `Anchor::apply_to_window(self, win, layer, exclusive_zone, margin)` сбрасывает старые якоря и применяет выбранную конфигурацию к окну.

## 3. Сопоставление мониторов с `config.bst`

Функция `find_display_for_monitor(monitor, &displays) -> Option<&DisplayConfig>` сопоставляет каждый `gdk::Monitor` с записями из блока `displays` в `config.bst` по системе весов (`match_score`):

1. **Модель монитора** (`monitor.model()` содержится в `cfg.name`) — `+4` балла.

2. **Производитель** (`monitor.manufacturer()` содержится в `cfg.name`) — `+2` балла.

3. **Координаты** (`geometry.x() == cfg.position[0]` и `y() == cfg.position[1]`) — `+3` балла.

4. **Разрешение** (`mode` до `@`, с учётом перестановки ширины и высоты при `transform: "90"`, `"270"`, `"flipped-90"` или `"flipped-270"`) — `+2` балла.

5. **Основной монитор** (`monitor.is_primary() == cfg.primary`) — `+1` балл.

Запись считается совпавшей при `model_match || (pos_match && score >= 5)`.

**Правило выбора конфигурации (`collect_monitor_configs` / `resolve_added_monitor`):**

* **Если конфиг `displays` заполнен** — для совпавших мониторов передаётся найденный `DisplayConfig` из `config.bst`.

* **Если `displays` пуст (`displays.is_empty()`)** — окна создаются на **всех** подключённых мониторах со стандартным `DisplayConfig` (`default_display_config`), где первый монитор из списка (`i == 0`) берётся как основной (`primary: true`), а остальные — как второстепенные (`primary: false`).

* **Если мониторов больше, чем в конфигурации, или монитор не найден в `displays`** — в `stderr` выводится предупреждение `Warning: unidentified monitors`, и окно для такого монитора всё равно запускается со стандартными значениями (`primary: false`, актуальные `mode`, `scale`, `position` с `gdk::Monitor` и `transform: "normal"`).

* Те же правила действуют при пересборке по `-u` и при горячем подключении нового монитора (`monitor-added`).

## 4. Инициализация и запуск (`BarricadeApp`)

### Создание экземпляра и дополнительные параметры

```rust
let barricade = BarricadeApp::new(
    "ru.bst.Barricade.bar", // application_id
    AppType::Panel,          // режим работы
    Layer::Top,              // слой из gtk_layer_shell::Layer
    Anchor::TopFulscreen,    // статичное крепление окна
    0,                       // margin (отступ от краёв)
);
```

При вызове `new` автоматически:

* регистрируется `StyleWatcher` с таймером опроса каждые `500 мс`;

* для `AppType::DeadlessPopup` вызывается `app.hold()`;

* для `AppType::Popup` и `AppType::DeadlessPopup` включается `ApplicationFlags::HANDLES_COMMAND_LINE`.

Дополнительные `Option`-параметры настраиваются через поля структуры или методы-билдеры:

| Параметр / Билдер | Тип | Значение по умолчанию (`None`) | Назначение |
| :--- | :--- | :--- | :--- |
| `floatable` / `.with_floatable(...)` | `Option<bool>` | `false` | Включает плавающий режим для `AppType::Panel`. |
| `lifetime` / `.set_lifetime(...)` | `Option<u64>` | `10_000` (10 с) | Время жизни (мс): задержка до скрытия плавающей панели в `AppType::Panel` или время жизни всплывающего окна в `AppType::DeadlessPopup` (`Some(0)` для `DeadlessPopup` отключает автозакрытие). |

### Сценарий 1: Статус-бар (`AppType::Panel`)

Подходит для основного бара. Внутри `run_panel` автоматически читает флаг обновления через `flags::panel::parse_env()` (`-u` / `--update`). При уже запущенном экземпляре отправляет `app.activate()`, при холодном старте с `-u` запускает приложение без проброса неизвестных флагов в GTK (`run_with_args`), пересобирает окна на всех мониторах и подписывается на `monitor-added`.

**Плавающий режим (`floatable`):**

* При `floatable = false` (по умолчанию) панель постоянно видна и сразу резервирует `exclusive_zone = 35`.

* При `floatable = true` панель стартует свёрнутой с `exclusive_zone = 0`, оставляя у привязанного края экрана прозрачную 2px-зону (`EventBox`).

* При наведении курсора на край экрана отменяется таймер скрытия, выставляется `exclusive_zone = 35`, и панель плавно выезжает через `gtk::Revealer` (направление анимации выбирается автоматически по `Anchor`).

* После ухода курсора с панели запускается таймер на `lifetime` мс (по умолчанию 10 секунд), после чего панель плавно сворачивается и сбрасывает `exclusive_zone` обратно в `0`.

```rust
use barricade_sdk::window_manage::app::{Anchor, AppType, BarricadeApp};
use gtk_layer_shell::Layer;
use ui::Ui;

fn main() -> anyhow::Result<()> {
    let barricade = BarricadeApp::new(
        "ru.bst.Barricade.bar",
        AppType::Panel,
        Layer::Top,
        Anchor::TopFulscreen,
        0,
    )
    .set_floatable(Some(true))
    .set_lifetime(Some(3000)); // 3 секунды вместо стандартных 10 с

    barricade.run_panel(|win, gtk_app, display_cfg| {
        // display_cfg: Option<&DisplayConfig> — настройки из config.bst или стандартные параметры монитора
        if let Some(cfg) = display_cfg {
            // Можно использовать cfg.primary, cfg.scale, cfg.transform и т.д.
        }
        let _ui = Ui::new(win, gtk_app);
    })
}
```

### Сценарий 2: Обычный попап (`AppType::Popup`)

Подходит для виджетов вроде регулятора звука или меню сети. Аргументы командной строки внутри `connect_command_line` автоматически разбираются через `flags::popup::parse(cmd.arguments())`. При первом запуске открывает окно с плавным раскрытием (`gtk::Revealer`), при повторном вызове с `-s` / `--switch`, нажатии `Esc` или потере фокуса — плавно сворачивает и закрывает окно.

```rust
use barricade_sdk::window_manage::app::{Anchor, AppType, BarricadeApp};
use gtk_layer_shell::Layer;
use ui::Ui;

fn main() -> anyhow::Result<()> {
    let barricade = BarricadeApp::new(
        "ru.bst.Barricade.sound",
        AppType::Popup,
        Layer::Overlay,
        Anchor::TopRight,
        10,
    );

    barricade.run_popup(|win, gtk_app| {
        let _ui = Ui::new(win, gtk_app);
    })
}
```

### Сценарий 3: Бессмертный демон-попап (`AppType::DeadlessPopup`)

Подходит для сервисов, которые должны жить в фоне постоянно (например, D-Bus сервер уведомлений), показывать постоянные окна на мониторах и по команде открывать/закрывать интерактивный попап (например, календарь/центр уведомлений).

Аргументы командной строки автоматически разбираются внутри `run_deadless_popup` через `flags::deadless_popup::parse(cmd.arguments())`:

* `-u` / `--update` — при повторном вызове пересобирает постоянные окна на всех текущих мониторах (не закрывая открытый попап и не дублируя подписку `monitor-added`);

* `-s` / `--switch` — открывает или закрывает всплывающее окно (`toggle_deadless_popup`). Открытый попап автоматически закрывается по истечении `lifetime` мс (по умолчанию `10_000` мс; `Some(0)` отключает таймер).

**Аргументы `run_deadless_popup`:**

1. `backend: FnOnce(&Application) -> anyhow::Result<S>` — запускается один раз на `startup`, поднимает фоновые задачи/сервер и возвращает общее состояние `S: Clone + 'static`.

2. `build_monitor_ui: Fn(&ApplicationWindow, &Application, &gdk::Monitor, Option<&DisplayConfig>, S)` — строит постоянное окно для каждого монитора (при старте, при `-u` и при `monitor-added`).

3. `build_popup_ui: Fn(&ApplicationWindow, &Application, S) -> anyhow::Result<()>` — строит всплывающее окно, переключаемое по `-s`.

```rust
use std::time::Duration;
use barricade_sdk::window_manage::app::{Anchor, AppType, BarricadeApp};
use gtk::glib;
use gtk_layer_shell::Layer;

fn main() -> anyhow::Result<()> {
    let barricade = BarricadeApp::new(
        "ru.bst.Barricade.notifications",
        AppType::DeadlessPopup,
        Layer::Overlay,
        Anchor::Top,
        10,
    )
    .set_lifetime(Some(5000)); // 5 секунд вместо стандартных 10 с

    barricade.run_deadless_popup(
        // 1. Запуск бэкенда (один раз при старте демона)
        |_app| {
            let store = NotificationStore::new();
            let (conn, rx) = lib::notification_server::start()?;
            let store_rx = store.clone();

            glib::timeout_add_local(Duration::from_millis(50), move || {
                let _keep_alive = &conn;
                while let Ok(ev) = rx.try_recv() {
                    store_rx.add(ev);
                }
                glib::ControlFlow::Continue
            });

            Ok(store)
        },
        // 2. UI постоянных окон на мониторах (всплывающие тосты уведомлений)
        |win, app, monitor, _display_cfg, store| {
            let _ui = ui::ui_notification::UiNotification::new(win, app, store, monitor.clone());
        },
        // 3. UI интерактивного попапа по клику/команде (календарь/список уведомлений)
        |win, app, store| {
            ui::ui_calendar::UiCalendar::new(win, app, store).map(|_| ())
        },
    )
}
```

## 5. Памятка по нюансам

* **Прозрачность углов и триггера:** для попапов (`Popup`, всплывающего окна в `DeadlessPopup`) и плавающей панели (`floatable = true`) автоматически выставляется `win.set_app_paintable(true)` и `rgba_visual`, чтобы скругления в CSS (`border-radius`) и 2px-зона триггера у края экрана оставались прозрачными.

* **Клавиатура в попапах:** для попапов включается `gtk_layer_shell::set_keyboard_interactivity(&win, true)`, поэтому работает закрытие по `Escape` и обработка фокуса.

* **Анимация `Revealer`:** длительность раскрытия `REVEAL_DURATION_MS = 250` мс (используется и в попапах, и в плавающей панели); плавное закрытие (`animated_close = true`) используется в `Popup`, а в `DeadlessPopup` попап закрывается сразу (`animated_close = false`) с отступом `10`.

* **Отступы, `exclusive_zone` и таймеры:** для обычной `Panel` в `apply_to_window` передаётся `exclusive_zone = 35` (применяется ко всем краевым и угловым якорям, кроме `Fulscreen`); в плавающей `Panel` `exclusive_zone` динамически переключается между `0` и `35`. Для `Popup` и `DeadlessPopup` `exclusive_zone = 0`. Таймеры `lifetime` корректно отменяются при уничтожении окна (`connect_destroy`).

* **Ошибка создания попапа:** если `build_popup_ui` в `DeadlessPopup` вернёт `Err(...)`, пустое окно автоматически уничтожится через `win.destroy()` и не заблокирует последующие открытия.

* **CSS и конфиг:** `StyleWatcher` сам следит за `~/.config/barricade/config.bst` и путём `stylesheet`. Если путь в конфиге поменялся или CSS-файл был отредактирован, стили обновятся автоматически в течение 500 мс.
