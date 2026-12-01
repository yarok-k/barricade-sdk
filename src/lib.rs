// # barricade-sdk
//
// Библиотека системных виджетов и утилит для статус-бара [Barricade](https://github.com/Barricade/barricade-bar).
//
// SDK инкапсулирует работу с оборудованием и системными службами, чтобы виджеты
// статус-бара могли получать информацию об аудио, батарее, раскладке клавиатуры,
// сети и парсить конфигурацию.
//
// ## Модули
//
// - [`system_connect`] — информация о системе и оборудовании (аудио, батарея,
//   Bluetooth, раскладка клавиатуры, сеть).
// - [`widget_manage`] — описание виджетов, парсинг YAML-конфига и трейт `WidgetTrait`.
//
// ## Пример
//
// ```no_run
// use barricade_sdk::system_connect::audio::AudioSinkLib;
//
// // Установить громкость на 50 %
// AudioSinkLib::set_volume(50);
// ```
//
// Сборка требует запущенный PipeWire (для `wpctl`), NetworkManager (для сети)
// и compositeur niri (для раскладок клавиатуры).
pub mod system_connect;
pub mod widget_manage;
pub mod window_manage;
