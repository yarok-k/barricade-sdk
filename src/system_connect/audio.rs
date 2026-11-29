use std::process::Command;
use anyhow::{Result, Error};
use std::collections::HashSet;
use std::collections::hash_map::DefaultHasher;
use std::env;
use std::fs;
use std::hash::{Hash, Hasher};
use std::path::PathBuf;
use std::sync::{Mutex, OnceLock};
use std::thread;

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

const SEP: &str = "\u{1f}";


const PLAYERS: &str = "spotify,%any";
/// URL обложек, которые мы уже пытались скачать в этом запуске (повторно не качаем).
static ATTEMPTED: OnceLock<Mutex<HashSet<PathBuf>>> = OnceLock::new();

const DEFAULT_SINK: &str = "@DEFAULT_AUDIO_SINK@";
const DEFAULT_SOURCE: &str = "@DEFAULT_AUDIO_SOURCE@";






#[derive(Clone)]
/// Обёртка для управления выходным аудиоустройством (саундкарта, колонки, наушники).
///
/// Все методы работают с устройством вывода по умолчанию (`@DEFAULT_AUDIO_SINK@`).
pub struct AudioSink {}

/// Обёртка для управления входным аудиоустройством (микрофон).
///
/// Примечание: в текущей реализации методы используют `@DEFAULT_AUDIO_SINK@`,
/// то есть по факту воздействуют на устройство вывода по умолчанию.
pub struct AudioMic {}

/// Обёртка для управления плеером
///
pub struct PlayerLib {}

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
pub struct Mic {
    pub isdefault: bool,
    pub id: i32,
    pub name: String,
}

pub struct PlayerState {
    pub status: PlaybackStatus,
    pub title: String,
    pub artist: String,
    pub album: String,
    /// `mpris:artUrl`: `file://...` или `http(s)://...`
    pub art_url: Option<String>,
    /// Текущая позиция в секундах.
    pub position: f64,
    /// Длина трека в секундах; 0.0, если плеер её не сообщает (стримы и т.п.).
    pub length: f64,
}


#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum PlaybackStatus {
    Playing,
    Paused,
    Stopped,
}

impl AudioSink {
    /// Устанавливает уровень громкости, значение от 0 до 100
    pub fn set_volume(pct: u32) {
        TechZone::wpctl(&["set-volume", DEFAULT_SINK, &format!("{}%", pct)]);
    }

    pub fn get_volume() -> u32 {
        TechZone::get_level(DEFAULT_SINK)
    }

    pub fn set_mute(mute: bool) {
        TechZone::wpctl(&["set-mute", DEFAULT_SINK, if mute { "1" } else { "0" }]);
    }

    pub fn switch_mute() {
        TechZone::wpctl(&["set-mute", DEFAULT_SINK, "toggle"]);
    }

    pub fn get_mute() -> bool {
        TechZone::get_muted(DEFAULT_SINK)
    }

    pub fn get_devices() -> Vec<Sink> {
        TechZone::parse_section("Sinks")
            .into_iter()
            .map(|(isdefault, id, name)| Sink { isdefault, id, name })
            .collect()
    }

    pub fn set_device(sink_id: i32) -> Result<(), Error> {
        TechZone::wpctl(&["set-default", &sink_id.to_string()]);
        Ok(())
    }

    /// Возвращает название иконки в формате freedesktop.
    pub fn get_icon_name() -> &'static str {
        let vol = Self::get_volume();
        if Self::get_mute() || vol == 0 {
            return "audio-volume-muted";
        }
        match vol {
            1..=30 => "audio-volume-low",
            31..=70 => "audio-volume-medium",
            _ => "audio-volume-high",
        }
    }
}

impl AudioMic {
    /// Устанавливает уровень усиления микрофона, значение от 0 до 100
    pub fn set_gain(pct: u32) {
        TechZone::wpctl(&["set-volume", DEFAULT_SOURCE, &format!("{}%", pct)]);
    }

    pub fn get_volume() -> u32 {
        TechZone::get_level(DEFAULT_SOURCE)
    }

    pub fn set_mute(mute: bool) {
        TechZone::wpctl(&["set-mute", DEFAULT_SOURCE, if mute { "1" } else { "0" }]);
    }

    pub fn switch_mute() {
        TechZone::wpctl(&["set-mute", DEFAULT_SOURCE, "toggle"]);
    }

    pub fn get_mute() -> bool {
        TechZone::get_muted(DEFAULT_SOURCE)
    }

    pub fn get_devices() -> Vec<Mic> {
        TechZone::parse_section("Sources")
            .into_iter()
            .map(|(isdefault, id, name)| Mic { isdefault, id, name })
            .collect()
    }

    pub fn set_device(mic_id: i32) -> Result<(), Error> {
        TechZone::wpctl(&["set-default", &mic_id.to_string()]);
        Ok(())
    }

    /// Возвращает название иконки в формате freedesktop.
    pub fn get_icon_name() -> &'static str {
        let gain = Self::get_volume();
        if Self::get_mute() || gain == 0 {
            return "microphone-sensitivity-muted";
        }
        match gain {
            1..=30 => "microphone-sensitivity-low",
            31..=70 => "microphone-sensitivity-medium",
            _ => "microphone-sensitivity-high",
        }
    }
}


//player
impl PlaybackStatus {
    fn parse(s: &str) -> Self {
        match s.trim() {
            "Playing" => Self::Playing,
            "Paused" => Self::Paused,
            _ => Self::Stopped,
        }
    }

    /// Иконка для кнопки play/pause в формате freedesktop.
    /// Показывает действие, которое случится по нажатию.
    pub fn icon_name(self) -> &'static str {
        match self {
            Self::Playing => "media-playback-pause-symbolic",
            Self::Paused | Self::Stopped => "media-playback-start-symbolic",
        }
    }
}

impl PlayerState {
    /// Строка вида "Исполнитель — Название" (для подсказки), если есть хоть что-то из этого.
    pub fn description(&self) -> Option<String> {
        match (self.artist.is_empty(), self.title.is_empty()) {
            (true, true) => None,
            (false, true) => Some(self.artist.clone()),
            (true, false) => Some(self.title.clone()),
            (false, false) => Some(format!("{} — {}", self.artist, self.title)),
        }
    }

    /// Можно ли показывать ползунок перемотки (длина трека известна).
    pub fn is_seekable(&self) -> bool {
        self.length > 0.0
    }
}

impl PlayerLib {
    pub fn play_pause() {
        TechZone::playerctl(&["play-pause"]);
    }

    pub fn play() {
        TechZone::playerctl(&["play"]);
    }

    pub fn pause() {
        TechZone::playerctl(&["pause"]);
    }

    pub fn stop() {
        TechZone::playerctl(&["stop"]);
    }

    pub fn next() {
        TechZone::playerctl(&["next"]);
    }

    pub fn previous() {
        TechZone::playerctl(&["previous"]);
    }

    /// Перематывает на абсолютную позицию (в секундах).
    /// Передаём целое число: дробная часть не нужна ползунку, а `playerctl`
    /// разбирает дроби по локали (при ru_RU «30.5» превратилось бы в 30).
    pub fn set_position(secs: f64) {
        let whole = secs.max(0.0).round() as u64;
        TechZone::playerctl(&["position", &whole.to_string()]);
    }

    /// "3:07" или "1:02:03" — для подписей у ползунка.
    pub fn format_time(secs: f64) -> String {
        let total = secs.max(0.0) as u64;
        let (h, m, s) = (total / 3600, total % 3600 / 60, total % 60);
        if h > 0 {
            format!("{h}:{m:02}:{s:02}")
        } else {
            format!("{m}:{s:02}")
        }
    }

    pub fn get_status() -> PlaybackStatus {
        TechZone::playerctl(&["status"])
            .map(|s| PlaybackStatus::parse(&s))
            .unwrap_or(PlaybackStatus::Stopped)
    }

    /// Возвращает название иконки в формате freedesktop для кнопки play/pause.
    pub fn get_icon_name() -> &'static str {
        Self::get_status().icon_name()
    }

    /// Состояние активного плеера одним вызовом playerctl.
    /// `None`, если плееров нет (или playerctl не установлен).
    pub fn get_state() -> Option<PlayerState> {
        let format = [
            "{{status}}",
            "{{title}}",
            "{{artist}}",
            "{{album}}",
            "{{mpris:artUrl}}",
            // обе величины playerctl отдаёт в микросекундах
            "{{position}}",
            "{{mpris:length}}",
        ]
        .join(SEP);

        let out = TechZone::playerctl(&["metadata", "--format", &format])?;
        let mut parts = out.split(SEP).map(str::trim);

        let status = PlaybackStatus::parse(parts.next()?);
        let title = parts.next().unwrap_or("").to_string();
        let artist = parts.next().unwrap_or("").to_string();
        let album = parts.next().unwrap_or("").to_string();
        let art_url = parts
            .next()
            .filter(|s| !s.is_empty())
            .map(str::to_string);
        // пустая строка (у стримов нет длины) -> 0
        let mut micros_to_secs = || {
            parts
                .next()
                .and_then(|s| s.parse::<i64>().ok())
                .map_or(0.0, |us| us.max(0) as f64 / 1_000_000.0)
        };
        let position = micros_to_secs();
        let length = micros_to_secs();

        Some(PlayerState { status, title, artist, album, art_url, position, length })
    }

    /// Превращает `mpris:artUrl` в локальный путь к картинке.
    /// - `file://` — просто путь (с раскодированием %XX);
    /// - `http(s)://` — файл из кэша; если его ещё нет, в фоне запускается
    ///   скачивание и пока возвращается `None` (картинка появится на одном из следующих вызовов).
    pub fn resolve_cover(url: &str) -> Option<PathBuf> {
        if let Some(rest) = url.strip_prefix("file://") {
            let path = PathBuf::from(TechZone::percent_decode(rest));
            return path.is_file().then_some(path);
        }
        if url.starts_with("http://") || url.starts_with("https://") {
            return TechZone::cached_cover(url);
        }
        None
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

    /// Уровень громкости/усиления в процентах для указанного узла.
    fn get_level(target: &str) -> u32 {
        TechZone::wpctl(&["get-volume", target])
            .and_then(|s| {
                s.split_whitespace()
                    .nth(1)
                    .and_then(|v| v.parse::<f32>().ok())
            })
            .map(|v| (v * 100.0).round() as u32)
            .unwrap_or(0)
    }

    fn get_muted(target: &str) -> bool {
        TechZone::wpctl(&["get-volume", target])
            .map(|s| s.contains("[MUTED]"))
            .unwrap_or(false)
    }

    /// Разбирает вывод `wpctl status` и возвращает устройства из секции
    /// раздела Audio ("Sinks" или "Sources") как (isdefault, id, name).
    fn parse_section(wanted: &str) -> Vec<(bool, i32, String)> {
        let Some(output) = TechZone::wpctl(&["status"]) else {
            return Vec::new();
        };

        let mut in_audio = false;
        let mut in_section = false;
        let mut items = Vec::new();

        for line in output.lines() {
            // Заголовок верхнего уровня (Audio / Video / Settings) — строка без отступа
            if line.chars().next().is_some_and(|c| c.is_alphabetic()) {
                in_audio = line.trim() == "Audio";
                in_section = false;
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
                in_section = section == wanted;
                continue;
            }

            if in_section {
                if let Some(item) = Self::parse_node_line(content) {
                    items.push(item);
                }
            }
        }

        items
    }

    fn parse_node_line(s: &str) -> Option<(bool, i32, String)> {
        // "*   51. Name [vol: 0.40]" или "52. Name [vol: 1.00 MUTED]"
        let (isdefault, s) = match s.strip_prefix('*') {
            Some(rest) => (true, rest.trim_start()),
            None => (false, s),
        };

        let (id_str, rest) = s.split_once('.')?;
        let id = id_str.trim().parse::<i32>().ok()?;

        let rest = rest.trim();
        // Отрезаем только хвостовой блок "[vol: ...]"
        let name = match rest.rfind(" [") {
            Some(i) if rest.ends_with(']') => &rest[..i],
            _ => rest,
        };

        Some((isdefault, id, name.trim().to_string()))
    }

    fn playerctl(args: &[&str]) -> Option<String> {

        let out = match Command::new("playerctl")
            .arg("--player")
            .arg(PLAYERS)
            .args(args)
            .output()
        {
            Ok(o) => o,
            Err(e) => {
                return None;
            }
        };

        if !out.status.success() {
            return None;
        }
        Some(String::from_utf8_lossy(&out.stdout).trim_end_matches('\n').to_string())
    }

    fn cache_dir() -> PathBuf {
        env::var_os("XDG_CACHE_HOME")
            .map(PathBuf::from)
            .filter(|p| p.is_absolute())
            .or_else(|| env::var_os("HOME").map(|h| PathBuf::from(h).join(".cache")))
            .unwrap_or_else(env::temp_dir)
            .join("barricade-sound")
            .join("covers")
    }

    fn cached_cover(url: &str) -> Option<PathBuf> {
        let mut hasher = DefaultHasher::new();
        url.hash(&mut hasher);
        let dir = Self::cache_dir();
        let path = dir.join(format!("{:016x}", hasher.finish()));

        if path.is_file() {
            return Some(path);
        }

        // каждый URL пробуем скачать один раз за запуск, чтобы не плодить curl'ы
        let attempted = ATTEMPTED.get_or_init(|| Mutex::new(HashSet::new()));
        if !attempted.lock().ok()?.insert(path.clone()) {
            return None;
        }

        let url = url.to_owned();
        thread::spawn(move || {
            if fs::create_dir_all(&dir).is_err() {
                return;
            }
            let tmp = path.with_extension("part");
            let ok = Command::new("curl")
                .args(["-sfL", "--max-time", "10", "-o"])
                .arg(&tmp)
                .arg(&url)
                .status()
                .is_ok_and(|s| s.success());
            if ok {
                let _ = fs::rename(&tmp, &path);
            } else {
                let _ = fs::remove_file(&tmp);
            }
        });
        None
    }

    fn percent_decode(s: &str) -> String {
        let bytes = s.as_bytes();
        let mut out = Vec::with_capacity(bytes.len());
        let mut i = 0;
        while i < bytes.len() {
            if bytes[i] == b'%' && i + 2 < bytes.len() {
                let hi = (bytes[i + 1] as char).to_digit(16);
                let lo = (bytes[i + 2] as char).to_digit(16);
                if let (Some(hi), Some(lo)) = (hi, lo) {
                    out.push((hi * 16 + lo) as u8);
                    i += 3;
                    continue;
                }
            }
            out.push(bytes[i]);
            i += 1;
        }
        String::from_utf8_lossy(&out).into_owned()
    }
}
