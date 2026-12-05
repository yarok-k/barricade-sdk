# Документация модуля `flags` (`panel.rs`, `popup.rs`, `deadless_popup.rs`)

Модуль инкапсулирует разбор аргументов командной строки на базе `clap` (`#[derive(Parser)]`) для всех трёх режимов работы [`BarricadeApp`](../barricadeapp.md): панелей (`panel`), обычных попапов (`popup`) и фоновых демонов (`deadless_popup`).

---

## 1. Структура модуля

* **`mod.rs`** — экспортирует подмодули `panel`, `popup` и `deadless_popup`.
* **`panel.rs`** — CLI-флаги для `AppType::Panel` (`-u` / `--update`).
* **`popup.rs`** — CLI-флаги для `AppType::Popup` (`-s` / `--switch`).
* **`deadless_popup.rs`** — CLI-флаги для `AppType::DeadlessPopup` (`-u` / `--update` и `-s` / `--switch`).

---

## 2. Сводка по модулям и флагам

| Модуль | Структура `Args` | Флаги | `parse(args: Vec<OsString>)` | `parse_env()` | Где используется в `BarricadeApp` |
| :--- | :--- | :--- | :--- | :--- | :--- |
| `flags::panel` | `Args { pub update: bool }` | `-u`, `--update` | `Result<bool, clap::Error>` | `bool` | `run_panel` (вызывает `parse_env()`) |
| `flags::popup` | `Args { pub switch: bool }` | `-s`, `--switch` | `Result<bool, clap::Error>` | `bool` | `run_popup` (вызывает `parse(cmd.arguments())`) |
| `flags::deadless_popup` | `Args { pub update: bool, pub switch: bool }` | `-u`, `--update`, `-s`, `--switch` | `Result<Args, clap::Error>` | `Args` | `run_deadless_popup` (вызывает `parse(cmd.arguments())`) |

---

## 3. Описание модулей

### `flags::panel` (`panel.rs`)

Используется для статус-баров (`AppType::Panel`).

* **Поля `Args`:**
  * `pub update: bool` (`#[arg(short, long)]` -> `-u` / `--update`) — пересобрать интерфейс и обновить список мониторов.
* **Функции:**
  * `pub fn parse(args: Vec<OsString>) -> Result<bool, clap::Error>` — разбирает переданный список аргументов через `Args::try_parse_from(args)` и возвращает значение `update`.
  * `pub fn parse_env() -> bool` — разбирает `std::env::args_os()` через `Args::parse()` и возвращает значение `update`.

```rust
use barricade_sdk::window_manage::flags::panel;

let should_update = panel::parse_env();
```

---

### `flags::popup` (`popup.rs`)

Используется для обычных всплывающих окон (`AppType::Popup`).

* **Поля `Args`:**
  * `pub switch: bool` (`#[arg(short, long)]` -> `-s` / `--switch`) — переключатель: запустить/показать, если окно не открыто; закрыть, если уже открыто.
* **Функции:**
  * `pub fn parse(args: Vec<OsString>) -> Result<bool, clap::Error>` — разбирает `args` через `Args::try_parse_from(args)` и возвращает значение `switch`.
  * `pub fn parse_env() -> bool` — разбирает аргументы текущего процесса и возвращает значение `switch`.

```rust
use barricade_sdk::window_manage::flags::popup;

let switch = popup::parse(cmd.arguments())?;
```

---

### `flags::deadless_popup` (`deadless_popup.rs`)

Используется для фоновых демонов (`AppType::DeadlessPopup`), которым требуется одновременно обновлять постоянные мониторные окна и переключать всплывающий попап.

* **Поля `Args`:**
  * `pub update: bool` (`#[arg(short, long)]` -> `-u` / `--update`) — пересобрать постоянные окна на мониторах и перечитать конфигурацию дисплеев.
  * `pub switch: bool` (`#[arg(short, long)]` -> `-s` / `--switch`) — переключить всплывающее окно демона.
* **Функции:**
  * `pub fn parse(args: Vec<OsString>) -> Result<Args, clap::Error>` — разбирает `args` через `Args::try_parse_from(args)` и возвращает всю структуру `Args`.
  * `pub fn parse_env() -> Args` — разбирает аргументы текущего процесса и возвращает `Args`.

```rust
use barricade_sdk::window_manage::flags::deadless_popup;

let args = deadless_popup::parse(cmd.arguments())?;
if args.update {
    // обновить окна мониторов
}
if args.switch {
    // переключить попап
}
```

---

## 4. Памятка по нюансам

* **Безопасный разбор в GTK `command_line`:** функции `parse(args: Vec<OsString>)` используют `Args::try_parse_from(args)` вместо `Args::parse()`, поэтому при некорректных флагах или `--help`/`--version` возвращают `Err(clap::Error)` и не завершают работающий демон; `BarricadeApp` печатает сообщение в `stderr` и возвращает код `1` из обработчика.
* **Разбор при холодном старте:** `parse_env()` использует `Args::parse()`, который сам выводит справку/версию/ошибку и завершает процесс при невалидных флагах. В `run_panel` вызов `parse_env()` происходит до `GApplication::run_with_args`, благодаря чему `-u` не передаётся внутрь `GApplication`.
* **Единый набор трейтов:** во всех трёх модулях `Args` реализует `#[derive(Parser, Debug, Clone, Default)]` и `#[command(version, about)]`.
