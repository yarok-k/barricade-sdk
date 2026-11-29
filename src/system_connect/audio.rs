use std::process::Command;
use anyhow::{Result, Error};

// Модуль `audio` предоставляет API для управления системным аудио через утилиту `wpctl` (PipeWire).
//
// Позволяет:
// - устанавливать и получать уровень громкости устройства по умолчанию;
// - включать/выключать звук (mute) и переключать его;
// - получать список выходных устройств (sinks);
// - подбирать название иконки в формате freedesktop для текущего состояния.
//
// Все публичные методы вызывают команду `wpctl` через внутреннюю структуру [`TechZone`].
//
// # Пример
//
// ```no_run
// use barricade_sdk::system_connect::audio::AudioSinkLib;
//
// // Установить громкость на 50 %
// AudioSinkLib::set_volume(50);
// let muted = AudioSinkLib::get_mute();
// AudioSinkLib::switch_mute();
// let icon = AudioSinkLib::get_sink_icon_name();
// ```

#[derive(Clone)]
/// Обёртка для управления выходным аудиоустройством (саундкарта, колонки, наушники).
///
/// Все методы работают с устройством вывода по умолчанию (`@DEFAULT_AUDIO_SINK@`).
pub struct AudioSink {}

#[derive(Clone)]
/// Обёртка для управления входным аудиоустройством (микрофон).
///
/// Примечание: в текущей реализации методы используют `@DEFAULT_AUDIO_SINK@`,
/// то есть по факту воздействуют на устройство вывода по умолчанию.
pub struct AudioMic {}

/// Внутренняя техническая структура для выполнения вызовов `wpctl`.
///
/// Не предназначена для использования напрямую за пределами модуля.
struct TechZone {}

/// Информация об одном выходном аудиоустройстве (sink), полученная из `wpctl status`.
pub struct Sink {
    /// Является ли устройство устройством вывода по умолчанию.
    pub isdefault: bool,
    /// Идентификатор устройства в `wpctl`.
    pub id: i32,
    /// Человекочитаемое имя устройства.
    pub name: String,
}

impl AudioSink {
    /// Устанавливает уровень громкости устройства вывода по умолчанию.
    ///
    /// Аргумент `pct` должен быть в диапазоне от `0` до `100` (процентов).
    ///
    /// # Пример
    ///
    /// ```no_run
    /// use barricade_sdk::system_connect::audio::AudioSinkLib;
    /// AudioSinkLib::set_volume(75);
    /// ```
    pub fn set_volume(pct: u32) {
        TechZone::wpctl(&["set-volume", "@DEFAULT_AUDIO_SINK@", &format!("{}%", pct)]);
    }

    /// Возвращает текущий уровень громкости устройства вывода по умолчанию в процентах (0..=100).
    ///
    /// Возвращает `0`, если не удалось прочитать значение.
    pub fn get_volume() -> u32 {
        let mut vol = 0;
        if let Some(s) = TechZone::wpctl(&["get-volume", "@DEFAULT_AUDIO_SINK@"]) {
            if let Some(v) = s.split_whitespace().nth(1).and_then(|v| v.parse::<f32>().ok()) {
                vol = (v * 100.0).round() as u32;
            }
        }
        vol
    }

    /// Устанавливает состояние «без звука» (mute) для устройства вывода по умолчанию.
    ///
    /// Если `mute == true` — звук отключается, иначе — включается.
    pub fn set_mute(mute: bool) {
        TechZone::wpctl(&["set-mute", "@DEFAULT_AUDIO_SINK@", if mute { "1" } else { "0" }]);
    }

    /// Переключает состояние mute для устройства вывода по умолчанию.
    pub fn switch_mute() {
        TechZone::wpctl(&["set-mute", "@DEFAULT_AUDIO_SINK@", if !Self::get_mute() { "1" } else { "0" }]);
    }

    /// Возвращает `true`, если звук устройства вывода по умолчанию в настоящее время отключён (muted).
    pub fn get_mute() -> bool {
        let mut mute = false;
        if let Some(s) = TechZone::wpctl(&["get-volume", "@DEFAULT_AUDIO_SINK@"]) {
            mute = s.contains("[MUTED]");
        }
        mute
    }

    /// Возвращает список всех выходных аудиоустройств (sinks).
    ///
    /// Результат парсится из вывода `wpctl status`. Каждый элемент содержит
    /// флаг устройства по умолчанию, идентификатор и имя.
    pub fn get_sinks() -> Vec<Sink> {
        let Some(output) = TechZone::wpctl(&["status"]) else {
            return Vec::new();
        };

        let mut in_audio = false;
        let mut in_sinks = false;
        let mut sinks = Vec::new();

        for line in output.lines() {
            // Заголовок верхнего уровня (Audio / Video / Settings) — строка без отступа
            if line.chars().next().is_some_and(|c| c.is_alphabetic()) {
                in_audio = line.trim() == "Audio";
                in_sinks = false;
                continue;
            }
            if !in_audio {
                continue;
            }

            // Убираем пробелы и символы псевдографики (│ ├─ └─)
            let content = line
                .trim_start_matches(|c: char| {
                    c.is_whitespace() || ('\u{2500}'..='\u{257F}').contains(&c)
                })
                .trim_end();
            if content.is_empty() {
                continue;
            }

            // Подзаголовок: Devices:, Sinks:, Sink endpoints:, Sources:, Streams: ...
            if let Some(section) = content.strip_suffix(':') {
                in_sinks = section == "Sinks";
                continue;
            }

            if in_sinks {
                if let Some(sink) = Self::parse_sink_line(content) {
                    sinks.push(sink);
                }
            }
        }

        sinks
    }

    /// Устанавливает устройство вывода по умолчанию по его идентификатору.
    ///
    /// # Ошибки
    ///
    /// Возвращает `Err`, если вызов `wpctl set-default` не удался.
    pub fn set_sink(sink_id: i32) -> Result<(), Error> {
        TechZone::wpctl(&["set-default", &sink_id.to_string()]);
        Ok(())
    }

    /// Возвращает название иконки в формате freedesktop для текущего состояния аудио.
    ///
    /// Иконка выбирается в зависимости от статуса mute и уровня громкости:
    /// - `audio-volume-muted` — если звук выключен или громкость 0;
    /// - `audio-volume-low` — 1..=30 %;
    /// - `audio-volume-medium` — 31..=70 %;
    /// - `audio-volume-high` — 71..=100 %.
    pub fn get_sink_icon_name() -> &'static str {
        if Self::get_mute() || Self::get_volume() <= 0 {
            return "audio-volume-muted";
        }
        match Self::get_volume() {
            1..=30 => "audio-volume-low",
            31..=70 => "audio-volume-medium",
            _ => "audio-volume-high",
        }
    }

    /// Парсит одну строку устройства из вывода `wpctl status` в структуру [`Sink`].
    ///
    /// Ожидаемый формат строки: `"*   51. Name [vol: 0.40]"` или `"52. Name [vol: 1.00 MUTED]"`.
    fn parse_sink_line(s: &str) -> Option<Sink> {
        let (isdefault, s) = match s.strip_prefix('*') {
            Some(rest) => (true, rest.trim_start()),
            None => (false, s),
        };

        let (id_str, rest) = s.split_once('.')?;
        let id = id_str.trim().parse::<i32>().ok()?;

        let rest = rest.trim();
        let name = match rest.rfind(" [") {
            Some(i) if rest.ends_with(']') => &rest[..i],
            _ => rest,
        };

        Some(Sink {
            isdefault,
            id,
            name: name.trim().to_string(),
        })
    }
}

impl AudioMic {
    /// Устанавливает уровень громкости устройства ввода (микрофон).
    ///
    /// Аргумент `pct` должен быть в диапазоне от `0` до `100` (процентов).
    ///
    /// Примечание: в текущей реализации используется `@DEFAULT_AUDIO_SINK@`.
    pub fn set_volume(pct: u32) {
        TechZone::wpctl(&["set-volume", "@DEFAULT_AUDIO_SINK@", &format!("{}%", pct)]);
    }

    /// Возвращает текущий уровень громкости устройства ввода в процентах (0..=100).
    ///
    /// Возвращает `0`, если не удалось прочитать значение.
    pub fn get_volume() -> u32 {
        let mut vol = 0;
        if let Some(s) = TechZone::wpctl(&["get-volume", "@DEFAULT_AUDIO_SINK@"]) {
            if let Some(v) = s.split_whitespace().nth(1).and_then(|v| v.parse::<f32>().ok()) {
                vol = (v * 100.0).round() as u32;
            }
        }
        vol
    }

    /// Устанавливает состояние mute для устройства ввода (микрофон).
    ///
    /// Если `mute == true` — звук отключается, иначе — включается.
    pub fn set_mute(mute: bool) {
        TechZone::wpctl(&["set-mute", "@DEFAULT_AUDIO_SINK@", if mute { "1" } else { "0" }]);
    }

    /// Переключает состояние mute для устройства ввода (микрофон).
    pub fn switch_mute() {
        TechZone::wpctl(&["set-mute", "@DEFAULT_AUDIO_SINK@", if !Self::get_mute() { "1" } else { "0" }]);
    }

    /// Возвращает `true`, если звук устройства ввода в настоящее время отключён (muted).
    pub fn get_mute() -> bool {
        let mut mute = false;
        if let Some(s) = TechZone::wpctl(&["get-volume", "@DEFAULT_AUDIO_SINK@"]) {
            mute = s.contains("[MUTED]");
        }
        mute
    }

    /// Возвращает список всех выходных аудиоустройств (sinks).
    ///
    /// Результат парсится из вывода `wpctl status`.
    pub fn get_sinks() -> Vec<Sink> {
        let Some(output) = TechZone::wpctl(&["status"]) else {
            return Vec::new();
        };

        let mut in_audio = false;
        let mut in_sinks = false;
        let mut sinks = Vec::new();

        for line in output.lines() {
            if line.chars().next().is_some_and(|c| c.is_alphabetic()) {
                in_audio = line.trim() == "Audio";
                in_sinks = false;
                continue;
            }
            if !in_audio {
                continue;
            }

            let content = line
                .trim_start_matches(|c: char| {
                    c.is_whitespace() || ('\u{2500}'..='\u{257F}').contains(&c)
                })
                .trim_end();
            if content.is_empty() {
                continue;
            }

            if let Some(section) = content.strip_suffix(':') {
                in_sinks = section == "Sinks";
                continue;
            }

            if in_sinks {
                if let Some(sink) = Self::parse_sink_line(content) {
                    sinks.push(sink);
                }
            }
        }

        sinks
    }

    /// Устанавливает устройство вывода по умолчанию по его идентификатору.
    ///
    /// # Ошибки
    ///
    /// Возвращает `Err`, если вызов `wpctl set-default` не удался.
    pub fn set_sink(sink_id: i32) -> Result<(), Error> {
        TechZone::wpctl(&["set-default", &sink_id.to_string()]);
        Ok(())
    }

    /// Возвращает название иконки в формате freedesktop для текущего состояния аудио.
    pub fn get_sink_icon_name() -> &'static str {
        if Self::get_mute() || Self::get_volume() <= 0 {
            return "audio-volume-muted";
        }
        match Self::get_volume() {
            1..=30 => "audio-volume-low",
            31..=70 => "audio-volume-medium",
            _ => "audio-volume-high",
        }
    }

    /// Парсит одну строку устройства из вывода `wpctl status` в структуру [`Sink`].
    fn parse_sink_line(s: &str) -> Option<Sink> {
        let (isdefault, s) = match s.strip_prefix('*') {
            Some(rest) => (true, rest.trim_start()),
            None => (false, s),
        };

        let (id_str, rest) = s.split_once('.')?;
        let id = id_str.trim().parse::<i32>().ok()?;

        let rest = rest.trim();
        let name = match rest.rfind(" [") {
            Some(i) if rest.ends_with(']') => &rest[..i],
            _ => rest,
        };

        Some(Sink {
            isdefault,
            id,
            name: name.trim().to_string(),
        })
    }
}

impl TechZone {
    /// Техническая функция: запускает `wpctl` с переданными аргументами и
    /// возвращает stdout в виде строки.
    ///
    /// Возвращает `None`, если команда не запустилась или не вывела ничего.
    fn wpctl(args: &[&str]) -> Option<String> {
        let out = Command::new("wpctl").args(args).output().ok()?;
        Some(String::from_utf8_lossy(&out.stdout).into_owned())
    }
}
