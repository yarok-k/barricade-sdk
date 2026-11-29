// Модуль `system_connect` предоставляет API для получения информации о состоянии
// системы и управления оборудованием компьютера.
//
// В модуле входят следующие подмодули:
// - [`audio`] — управление громкостью и микрофоном через `wpctl` (PipeWire).
// - [`battery`] — состояние батареи и подбор иконок уровня заряда.
// - [`bluetooth`] — Bluetooth (заглушка, функционал ещё не реализован).
// - [`layout`] — раскладки клавиатуры через IPC compositeur niri.
// - [`network`] — сетевые интерфейсы и состояние соединений через NetworkManager.

pub mod audio;
pub mod battery;
pub mod bluetooth;
pub mod layout;
pub mod network;
pub mod notifications_client;
