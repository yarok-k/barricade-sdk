use anyhow::Result;
use nmrs::{DeviceState, NetworkManager};
use std::sync::OnceLock;
use tokio::runtime::{Builder, Runtime};
use std::thread;

// Модуль `network` предоставляет API для получения информации о сетевых
// интерфейсах и состоянии соединений через NetworkManager (dbus).
//
// Позволяет:
// - получить список всех сетевых устройств (Wi-Fi и проводные);
// - для Wi-Fi определить уровень сигнала текущей подключённой сети;
// - для проводного соединения определить скорость(link speed);
// - подобрать название иконки в формате freedesktop для каждого устройства.
//
// Внутренне используется однопоточный Tokio-рантайм для вызова асинхронного
// API `nmrs`.

/// Информация об одном сетевом устройстве.
#[derive(Debug)]
pub struct Device {
    /// Имя сетевого интерфейса (например, `wlan0`, `eth0`).
    pub name: String,
    /// Уровень сигнала Wi-Fi в процентах. `None` для проводных интерфейсов.
    pub power: Option<u8>,
    /// Скорость соединения в Мбит/с. `0`, если неизвестна.
    pub speed: u32,
    /// Текущее состояние соединения.
    pub status: ConnectionStates,
    /// Тип соединения (Wi-Fi или проводное).
    pub ctype: ConnectionTypes,
}

impl Device {
    /// Создаёт новый экземпляр `Device`.
    pub fn new(
        name: String,
        power: Option<u8>,
        speed: u32,
        status: ConnectionStates,
        ctype: ConnectionTypes,
    ) -> Self {
        Self { name, power, speed, status, ctype }
    }

    /// Возвращает название иконки в формате freedesktop для устройства.
    ///
    /// Иконка подбирается в зависимости от типа соединения, его состояния и,
    /// для Wi-Fi, уровня сигнала.
    pub fn get_icon(&self) -> String {
        let name = match (&self.ctype, &self.status) {
            (ConnectionTypes::WiFi, ConnectionStates::Connected) => match self.power.unwrap_or(0) {
                80..=100 => "network-wireless-signal-excellent-symbolic",
                55..=79 => "network-wireless-signal-good-symbolic",
                30..=54 => "network-wireless-signal-ok-symbolic",
                1..=29 => "network-wireless-signal-weak-symbolic",
                _ => "network-wireless-signal-none-symbolic",
            },
            (ConnectionTypes::WiFi, ConnectionStates::Connecting) => "network-wireless-acquiring-symbolic",
            (ConnectionTypes::WiFi, ConnectionStates::NotConnected) => "network-wireless-offline-symbolic",
            (ConnectionTypes::Wired, ConnectionStates::Connected) => "network-wired-symbolic",
            (ConnectionTypes::Wired, ConnectionStates::Connecting) => "network-wired-acquiring-symbolic",
            (ConnectionTypes::Wired, ConnectionStates::NotConnected) => "network-wired-disconnected-symbolic",
        };
        name.to_string()
    }
}

/// Тип сетевого соединения.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ConnectionTypes {
    /// Беспроводное соединение (Wi-Fi).
    WiFi,
    /// Проводное соединение (Ethernet).
    Wired,
}

/// Состояние сетевого соединения.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ConnectionStates {
    /// Соединение установлено и активно.
    Connected,
    /// Соединение отсутствует.
    NotConnected,
    /// Соединение устанавливается.
    Connecting,
}

/// Точка входа для получения сетевой информации через NetworkManager.
pub struct Network {}

impl Network {
    /// Возвращает ссылку на глобальный однопоточный Tokio-рантайм,
    /// создавая его при первом обращении.
    fn runtime() -> &'static Runtime {
        static RT: OnceLock<Runtime> = OnceLock::new();
        RT.get_or_init(|| {
            Builder::new_current_thread()
                .enable_all()
                .build()
                .expect("failed to build tokio runtime")
        })
    }

    /// Преобразует состояние устройства `nmrs::DeviceState` в [`ConnectionStates`].
    fn map_state(state: &DeviceState) -> ConnectionStates {
        if *state == DeviceState::Activated {
            ConnectionStates::Connected
        } else if state.is_transitional() {
            ConnectionStates::Connecting
        } else {
            ConnectionStates::NotConnected
        }
    }

    /// Читает скорость(link speed) проводного интерфейса из sysfs.
    ///
    /// Возвращает `0`, если файл недоступен или скорость не определена.
    fn wired_speed(iface: &str) -> u32 {
        std::fs::read_to_string(format!("/sys/class/net/{iface}/speed"))
            .ok()
            .and_then(|s| s.trim().parse::<i32>().ok())
            .filter(|v| *v > 0)
            .map(|v| v as u32)
            .unwrap_or(0)
    }

    /// Возвращает список всех сетевых устройств с их текущим состоянием.
    ///
    /// Для беспроводных интерфейсов дополнительно определяется уровень сигнала
    /// текущей подключённой сети, для проводных — скорость соединения.
    ///
    /// # Ошибки
    ///
    /// Возвращает `Err`, если не удалось инициализировать NetworkManager или
    /// получить список устройств.
    pub fn get_devices() -> Result<Vec<Device>> {
        Self::runtime().block_on(async {
            let nm = NetworkManager::new().await?;
            let raw = nm.list_devices().await?;
            let current_ssid = nm.current_ssid().await;

            let mut out = Vec::new();
            for d in raw {
                let status = Self::map_state(&d.state);

                if d.is_wireless() {
                    // Уровень сигнала ищем среди сетей именно этого интерфейса
                    let power = match (&status, &current_ssid) {
                        (ConnectionStates::Connected, Some(ssid)) => nm
                            .list_networks(Some(&d.interface))
                            .await?
                            .into_iter()
                            .find(|n| &n.ssid == ssid)
                            .and_then(|n| n.strength)
                            .unwrap_or(0),
                        _ => 0,
                    };
                    out.push(Device::new(
                        d.interface,
                        Some(power),
                        0,
                        status,
                        ConnectionTypes::WiFi,
                    ));
                } else if d.is_wired() {
                    let speed = Self::wired_speed(&d.interface);
                    out.push(Device::new(
                        d.interface,
                        None,
                        speed,
                        status,
                        ConnectionTypes::Wired,
                    ));
                }
            }
            Ok(out)
        })
    }
    pub fn start_poller() {
        POLLER.call_once(|| {
            thread::Builder::new()
                .name("network-poller".into())
                .spawn(|| loop {
                    match Network::get_devices() {
                        Ok(devices) => {
                            let icon = Self::pick_icon(&devices);
                            if let Ok(mut guard) = LATEST_ICON.lock() {
                                *guard = icon;
                            }
                        }
                        Err(e) => eprintln!("network poll failed: {e:#}"),
                    }
                    thread::sleep(POLL_INTERVAL);
                })
                .expect("failed to spawn network poller thread");
        });
    }
}
