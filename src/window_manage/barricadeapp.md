# Документация модуля `BarricadeApp` (`app.rs` + `css_loader.rs`)

Модуль инкапсулирует жизненный цикл GTK-приложений экосистемы **Barricade**, автоматическую горячую перезагрузку стилей CSS/конфига (`StyleWatcher`), работу с `gtk-layer-shell`, позиционирование окон (`Anchor`) и сопоставление физических мониторов (`gdk::Monitor`) с конфигурацией `displays` из `config.bst`.

---

## 1. Структура модуля

* **`css_loader.rs` (`StyleWatcher`)** — следит за временем модификации (`mtime`) файла `~/.config/barricade/config.bst` и указанного в нём CSS-файла (`stylesheet`). При изменении перечитывает конфиг и перезагружает стили в единый `CssProvider` без утечек.
* **`app.rs` (`BarricadeApp`, `AppType`, `Anchor`)** — обёртка над `gtk::Application`, которая настраивает флаги приложения, поведение окон, слой (`gtk_layer_shell::Layer`), якоря (`Anchor`) и привязку к дисплеям.

---

## 2. Основные типы и перечисления

### `AppType` — режим работы приложения

Определяет, как приложение стартует, обрабатывает аргументы командной строки и управляет окнами:

| Вариант | Назначение | Флаги `gtk::Application` | Поведение процесса |
| :--- | :--- | :--- | :--- |
| `AppType::Panel` | Постоянная панель (статус-бар) на мониторах | Стандартные (`FLAGS_NONE`) | Создаёт окна на подходящих мониторах; поддерживает обновление через `app.activate()` (флаг `-u`). |
| `AppType::Popup` | Всплывающее меню (звук, сеть и т.д.) | `HANDLES_COMMAND_LINE` | Работает как toggle: при повторном вызове закрывает окно с анимацией `Revealer` и завершает процесс. |
| `AppType::DeadlessPopup` | Фоновый демон + всплывайки + попап (уведомления/календарь) | `HANDLES_COMMAND_LINE` + `app.hold()` | Не завершается при закрытии окон, держит фоновый `backend`, рисует постоянные окна на мониторах и открывает toggle-попап по команде. |

---

### `Anchor` — позиционирование окна

Задаёт края привязки (`gtk_layer_shell::Edge`), отступы (`margin`) и резервирование места (`exclusive_zone`):

* **На всю ширину / высоту (с `exclusive_zone`):**
  * `Anchor::TopFulscreen` — верхний край + левый + правый.
  * `Anchor::BottomFulscreen` — нижний край + левый + правый.
  * `Anchor::LeftFulscreen` — левый край + верхний + нижний.
  * `Anchor::RightFulscreen` — правый край + верхний + нижний.
* **По центру стороны:**
  * `Anchor::Top`, `Anchor::Bottom`, `Anchor::Left`, `Anchor::Right`.
* **По углам:**
  * `Anchor::TopLet` (верхний левый угол), `Anchor::TopRight` (верхний правый угол), `Anchor::BottomLeft` (нижний левый угол), `Anchor::BottomRight` (нижний правый угол).

Метод `Anchor::apply_to_window(&self, win, layer, exclusive_zone, margin)` сбрасывает старые якоря и применяет выбранную конфигурацию к окну.

---

## 3. Сопоставление мониторов с `config.bst`

Функция `find_display_for_monitor(monitor, &displays) -> Option<&DisplayConfig>` сопоставляет каждый `gdk::Monitor` с записями из блока `displays` в `config.bst` по системе весов (`match_score`):

1. **Модель монитора** (`monitor.model()` содержится в `cfg.name`) — `+4` балла.
2. **Производитель** (`monitor.manufacturer()` содержится в `cfg.name`) — `+2` балла.
3. **Координаты** (`geometry.x() == cfg.position[0]` и `y() == cfg.position[1]`) — `+3` балла.
4. **Разрешение** (`mode` до `@`, с учётом перестановки ширины и высоты при `transform: "90"` или `"270"`) — `+2` балла.
5. **Основной монитор** (`monitor.is_primary() == cfg.primary`) — `+1` балл.

**Правило фильтрации:**
* Если блок `displays` в `config.bst` пуст (`displays.is_empty()`), окна создаются на **всех** подключённых мониторах.
* Если `displays` заполнен, окна создаются **только** для мониторов, нашедших пару в конфиге (`matched.is_some()`), а сопоставленный `&DisplayConfig` передаётся в коллбэк создания UI.

---

## 4. Инициализация и запуск (`BarricadeApp`)

### Создание экземпляра

```rust
let barricade = BarricadeApp::new(
    "ru.bst.Barricade.bar", // application_id
    AppType::Panel,          // режим работы
    Layer::Top,              // слой из gtk_layer_shell::Layer
    Anchor::TopFulscreen,    // статичное крепление окна
);
```

При вызове `new` автоматически:
* регистрируется `StyleWatcher` с таймером опроса каждые `500 мс`;
* для `AppType::DeadlessPopup` вызывается `app.hold()`.

---

### Сценарий 1: Статус-бар (`AppType::Panel`)

Подходит для основного бара. Поддерживает горячее перестроение окон при повторном запуске с флагом обновления (`-u` / `--update`) и автоматическое добавление окна при подключении нового монитора (`monitor-added`).

```rust
use barricade_app::{Anchor, AppType, BarricadeApp};
use gtk_layer_shell::Layer;
use lib::flags::parse_flags;
use ui::Ui;

fn main() -> anyhow::Result<()> {
    let args = parse_flags();

    let barricade = BarricadeApp::new(
        "ru.bst.Barricade.bar",
        AppType::Panel,
        Layer::Top,
        Anchor::TopFulscreen,
    );

    barricade.run_panel(args.update, |win, gtk_app, display_cfg| {
        // display_cfg: Option<&DisplayConfig> — настройки текущего монитора из config.bst
        if let Some(cfg) = display_cfg {
            // Можно использовать cfg.primary, cfg.scale, cfg.transform и т.д.
        }
        let _ui = Ui::new(win, gtk_app);
    })
}
```

---

### Сценарий 2: Обычный попап (`AppType::Popup`)

Подходит для виджетов вроде регулятора звука или меню сети. При первом запуске открывает окно с плавным раскрытием (`gtk::Revealer`), при повторном вызове (если `parse_toggle` вернул `Ok(true)`), нажатии `Esc` или потере фокуса — плавно сворачивает и закрывает окно.

```rust
use barricade_app::{Anchor, AppType, BarricadeApp};
use gtk_layer_shell::Layer;
use ui::Ui;

fn main() -> anyhow::Result<()> {
    let barricade = BarricadeApp::new(
        "ru.bst.Barricade.sound",
        AppType::Popup,
        Layer::Overlay,
        Anchor::TopRight,
    );

    barricade.run_popup(
        |args| lib::flags::parse(args), // парсер аргументов командной строки -> Result<bool, glib::Error>
        |win, gtk_app| {
            let _ui = Ui::new(win, gtk_app);
        },
    )
}
```

---

### Сценарий 3: Бессмертный демон-попап (`AppType::DeadlessPopup`)

Подходит для сервисов, которые должны жить в фоне постоянно (например, D-Bus сервер уведомлений), показывать всплывающие окна на мониторах и по команде открывать/закрывать интерактивный попап (например, календарь/центр уведомлений).

**Сигнатура `run_deadless_popup`:**
1. `backend: FnOnce(&Application) -> anyhow::Result<S>` — запускается один раз на `startup`, поднимает фоновые задачи/сервер и возвращает общее состояние `S: Clone + 'static`.
2. `parse_toggle: Fn(Vec<glib::GString>) -> Result<bool, glib::Error>` — разбирает аргументы при каждом вызове бинарника.
3. `build_monitor_ui: Fn(&ApplicationWindow, &Application, &gdk::Monitor, Option<&DisplayConfig>, S)` — строит постоянное окно для каждого подходящего монитора (и при `monitor-added`).
4. `build_popup_ui: Fn(&ApplicationWindow, &Application, S) -> anyhow::Result<()>` — строит всплывающее окно, переключаемое по команде.

```rust
use std::time::Duration;
use barricade_app::{Anchor, AppType, BarricadeApp};
use gtk::glib;
use gtk_layer_shell::Layer;

fn main() -> anyhow::Result<()> {
    let barricade = BarricadeApp::new(
        "ru.bst.Barricade.notifications",
        AppType::DeadlessPopup,
        Layer::Overlay,
        Anchor::Top,
    );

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
        // 2. Разбор флагов командной строки
        |args| lib::flags::parse(args),
        // 3. UI постоянных окон на мониторах (всплывающие тосты уведомлений)
        |win, app, monitor, _display_cfg, store| {
            let _ui = ui::ui_notification::UiNotification::new(win, app, store, monitor.clone());
        },
        // 4. UI интерактивного попапа по клику/команде (календарь/список уведомлений)
        |win, app, store| {
            ui::ui_calendar::UiCalendar::new(win, app, store).map(|_| ())
        },
    )
}
```

---

## 5. Памятка по нюансам

* **Прозрачность углов:** для попапов (`Popup` и всплывающего окна в `DeadlessPopup`) автоматически выставляется `win.set_app_paintable(true)` и `rgba_visual`, чтобы скругления в CSS (`border-radius`) не имели чёрных углов.
* **Клавиатура в попапах:** для попапов включается `gtk_layer_shell::set_keyboard_interactivity(&win, true)`, поэтому работает закрытие по `Escape` и обработка фокуса.
* **Ошибка создания попапа:** если `build_popup_ui` в `DeadlessPopup` вернёт `Err(...)`, пустое окно автоматически уничтожится через `win.destroy()` и не заблокирует последующие открытия.
* **CSS и конфиг:** `StyleWatcher` сам следит за `~/.config/barricade/config.bst` и путём `stylesheet`. Если путь в конфиге поменялся или CSS-файл был отредактирован, стили обновятся автоматически в течение 500 мс.