use std::fs;
use std::path::Path;
use anyhow::{Result,Error};

// Модуль `battery` предоставляет API для получения информации о состоянии
// батареи ноутбука из системного каталога `/sys/class/power_supply`.
//
// Позволяет:
// - читать текущий уровень заряда в процентах;
// - определять статус зарядки (зарядка, разрядка, полная, неизвестно и т.д.);
// - подбирать название иконки в формате freedesktop для отображения в статус-баре.
//
// Данные берутся из файлов `/sys/class/power_supply/BAT0/capacity` и
// `/sys/class/power_supply/BAT0/status`. Если батареи нет, уровень заряда
// считается `-1`, а статус — [`BatteryStatus::NoBattery`].

/// Статус батареи.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum BatteryStatus {
    /// Батарея в настоящее время заряжается.
    Charging,
    /// Батарея разряжается.
    Discharging,
    /// Батарея полностью заряжена.
    Full,
    /// Статус не может быть определён.
    Unknown,
    /// Батарея подключена к сети, но не заряжается.
    NotCharging,
    /// Батареи нет (например, стационарный ПК).
    NoBattery,
}

/// Информация о батареи: уровень заряда и текущий статус.
///
/// Экземпляр создаётся через [`BatteryLib::new`], который сразу выполняет
/// первое чтение данных из sysfs. Для обновления данных используйте
/// [`BatteryLib::update`].
#[derive(Clone, Copy)]
pub struct Battery {
}

const CAPACITY_FILE_PATH: &str = "/sys/class/power_supply/BAT0/capacity";
const BATTERY_STATUS_FILE_PATH: &str = "/sys/class/power_supply/BAT0/status";

impl Battery {
    pub fn get_capacity() -> Result<i32> {
        if !Self::get_directory() {
            return Ok(-1)
        }
        Ok(fs::read_to_string(CAPACITY_FILE_PATH)?.trim().parse().unwrap_or(-1))


    }
    pub fn get_status() -> Result<BatteryStatus> {
        if !Self::get_directory() {
            return Ok(BatteryStatus::NoBattery)
        }
        Ok(match fs::read_to_string(BATTERY_STATUS_FILE_PATH)?.trim() {
            "Charging" => BatteryStatus::Charging,
            "Discharging" => BatteryStatus::Discharging,
            "Full" => BatteryStatus::Full,
            "Not charging" | "Not Charging" => BatteryStatus::NotCharging,
            _ => BatteryStatus::Unknown,
        })
    }

    fn get_directory() -> bool {
        let power_supply_path = "/sys/class/power_supply";
        let mut has_devices = false;
        if Path::new(power_supply_path).exists() {
            if let Ok(mut entries) = fs::read_dir(power_supply_path) {
                if entries.next().is_some() {
                    if Path::new(CAPACITY_FILE_PATH).exists() {
                        has_devices = true;
                    }
                }
            }
        }
        has_devices
    }

    /// уровня заряда с шагом 10 %.
    pub fn get_icon_name() -> Result<String> {
        use BatteryStatus::*;

        // Если батареи нет, возвращае пустую строку
        if Self::get_capacity()? == -1 || Self::get_status()? == NoBattery {
            return Ok("".to_string());
        }
        Ok(match (Self::get_status()?, Self::get_capacity()?) {
            (Full, _) => "battery-level-100".to_string(),

            // Заряжается (Charging) (с молнией)
            (Charging, 0..=5) => "battery-level-0-charging-symbolic".to_string(),
            (Charging, 6..=10) => "battery-level-10-charging-symbolic".to_string(),
            (Charging, 11..=20) => "battery-level-20-charging-symbolic".to_string(),
            (Charging, 21..=30) => "battery-level-30-charging-symbolic".to_string(),
            (Charging, 31..=40) => "battery-level-40-charging-symbolic".to_string(),
            (Charging, 41..=50) => "battery-level-50-charging-symbolic".to_string(),
            (Charging, 51..=60) => "battery-level-60-charging-symbolic".to_string(),
            (Charging, 61..=70) => "battery-level-70-charging-symbolic".to_string(),
            (Charging, 71..=80) => "battery-level-80-charging-symbolic".to_string(),
            (Charging, 81..=100) => "battery-level-100-charging-symbolic".to_string(),

            // Разряжается (Discharging)
            (_, 0..=5) => "battery-level-0".to_string(),
            (_, 6..=10) => "battery-level-10".to_string(),
            (_, 11..=20) => "battery-level-20".to_string(),
            (_, 21..=30) => "battery-level-30".to_string(),
            (_, 31..=40) => "battery-level-40".to_string(),
            (_, 41..=50) => "battery-level-50".to_string(),
            (_, 51..=60) => "battery-level-60".to_string(),
            (_, 61..=70) => "battery-level-70".to_string(),
            (_, 71..=80) => "battery-level-80".to_string(),
            (_, 81..=100) => "battery-level-100".to_string(),

            // Все остальные непредвиденные случаи
            _ => "battery-level-0".to_string(),
        })
    }
}
