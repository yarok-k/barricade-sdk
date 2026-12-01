use std::collections::HashMap;
use std::fmt;
use std::fs;
use std::path::{Path, PathBuf};
use std::time::SystemTime;

use anyhow::{Context, Result};
use serde::de::{self, MapAccess, SeqAccess, Visitor};
use serde::{Deserialize, Deserializer};

// Модуль `parcer` реализует парсер YAML-конфигурации статус-бара Barricade.
//
// Конфиг по умолчанию хранится в `~/.config/barricade/config.bst` и описывает:
// - виджеты в левой, центральной и правой частях бара (`elements`);
// - опциональный путь к CSS-файлу оформления (`stylesheet`);
// - конфигурацию подключённых дисплеев (`displays`).

const DEFAULT_CONFIG: &str = "\
elements:
  left:
  center:
    - \"clock\"
  right:
stylesheet: \"\"
displays: []
";

/// Позиции элементов на панели.
#[derive(Debug, Clone, Copy, Deserialize, PartialEq, Eq, Hash)]
#[serde(rename_all = "lowercase")]
pub enum ElementPos {
    /// Левая часть бара.
    Left,
    /// Центральная часть бара.
    Center,
    /// Правая часть бара.
    Right,
}

/// Типы элементов для парсинга YAML.
#[derive(Debug, Clone, Deserialize, PartialEq, Eq, Hash)]
#[serde(rename_all = "lowercase")]
pub enum ElementType {
    /// Часы.
    Clock,
    /// Индикатор аудио.
    Audio,
    /// Индикатор раскладки клавиатуры.
    Layout,
    /// Индикатор сети.
    Network,
    /// Индикатор батареи.
    Battery,
}

/// Элемент списка в YAML. Поддерживаются оба формата:
///   - `"clock"`
///   - `audio: "/path/to/command"`
#[derive(Debug, Deserialize)]
#[serde(untagged)]
enum ElementEntry {
    Plain(ElementType),
    WithCommand(HashMap<ElementType, Option<String>>),
}

impl ElementEntry {
    fn into_specs(self) -> Vec<ElementSpec> {
        match self {
            ElementEntry::Plain(t) => vec![ElementSpec {
                kind: t,
                command: None,
            }],
            ElementEntry::WithCommand(map) => map
                .into_iter()
                .map(|(kind, cmd)| ElementSpec {
                    kind,
                    command: normalize(cmd),
                })
                .collect(),
        }
    }
}

/// Параметры одного дисплея из блока `displays -> display`.
#[derive(Debug, Clone, PartialEq)]
pub struct DisplayConfig {
    /// Имя / идентификатор вывода.
    pub name: String,
    /// Является ли дисплей основным.
    pub primary: bool,
    /// Режим работы (разрешение и частота обновления).
    pub mode: String,
    /// Масштаб интерфейса.
    pub scale: f64,
    /// Поворот / трансформация вывода (например, `"normal"` или `"270"`).
    pub transform: String,
    /// Координаты позиции дисплея `[x, y]`.
    pub position: [i32; 2],
}

#[derive(Debug, Deserialize)]
struct RawDisplayWrapper {
    display: DisplayConfig,
}

#[derive(Debug, Deserialize,PartialEq,Eq,Hash)]
#[serde(field_identifier, rename_all = "lowercase")]
enum DisplayField {
    Name,
    Primary,
    Mode,
    Scale,
    Transform,
    Position,
}

impl<'de> Deserialize<'de> for DisplayConfig {
    fn deserialize<D>(deserializer: D) -> std::result::Result<Self, D::Error>
    where
        D: Deserializer<'de>,
    {
        struct DisplayConfigVisitor;

        impl DisplayConfigVisitor {
            fn apply_field<E: de::Error>(
                field: DisplayField,
                value: serde_yaml::Value,
                name: &mut Option<String>,
                primary: &mut Option<bool>,
                mode: &mut Option<String>,
                scale: &mut Option<f64>,
                transform: &mut Option<String>,
                position: &mut Option<[i32; 2]>,
            ) -> std::result::Result<(), E> {
                match field {
                    DisplayField::Name => {
                        *name = Some(serde_yaml::from_value(value).map_err(E::custom)?);
                    }
                    DisplayField::Primary => {
                        *primary = Some(serde_yaml::from_value(value).map_err(E::custom)?);
                    }
                    DisplayField::Mode => {
                        *mode = Some(serde_yaml::from_value(value).map_err(E::custom)?);
                    }
                    DisplayField::Scale => {
                        *scale = Some(serde_yaml::from_value(value).map_err(E::custom)?);
                    }
                    DisplayField::Transform => {
                        *transform = Some(serde_yaml::from_value(value).map_err(E::custom)?);
                    }
                    DisplayField::Position => {
                        *position = Some(serde_yaml::from_value(value).map_err(E::custom)?);
                    }
                }
                Ok(())
            }
        }

        impl<'de> Visitor<'de> for DisplayConfigVisitor {
            type Value = DisplayConfig;

            fn expecting(&self, formatter: &mut fmt::Formatter) -> fmt::Result {
                formatter.write_str("a sequence of single-key display entries or a display map")
            }

            // Формат вида:
            // - name: "..."
            // - primary: true
            // - position: [1440, 450]
            fn visit_seq<A>(self, mut seq: A) -> std::result::Result<Self::Value, A::Error>
            where
                A: SeqAccess<'de>,
            {
                let mut name = None;
                let mut primary = None;
                let mut mode = None;
                let mut scale = None;
                let mut transform = None;
                let mut position = None;

                while let Some(entry_map) = seq.next_element::<HashMap<DisplayField, serde_yaml::Value>>()? {
                    if entry_map.is_empty() {
                        continue;
                    }
                    if entry_map.len() > 1 {
                        return Err(de::Error::custom(
                            "expected single-key map items inside display sequence",
                        ));
                    }
                    for (field, value) in entry_map {
                        Self::apply_field(
                            field,
                            value,
                            &mut name,
                            &mut primary,
                            &mut mode,
                            &mut scale,
                            &mut transform,
                            &mut position,
                        )?;
                    }
                }

                Ok(DisplayConfig {
                    name: name.ok_or_else(|| de::Error::missing_field("name"))?,
                    primary: primary.unwrap_or(false),
                    mode: mode.ok_or_else(|| de::Error::missing_field("mode"))?,
                    scale: scale.ok_or_else(|| de::Error::missing_field("scale"))?,
                    transform: transform.ok_or_else(|| de::Error::missing_field("transform"))?,
                    position: position.ok_or_else(|| de::Error::missing_field("position"))?,
                })
            }

            // Резервный формат стандартного YAML-словаря:
            // name: "..."
            // primary: true
            fn visit_map<M>(self, mut map: M) -> std::result::Result<Self::Value, M::Error>
            where
                M: MapAccess<'de>,
            {
                let mut name = None;
                let mut primary = None;
                let mut mode = None;
                let mut scale = None;
                let mut transform = None;
                let mut position = None;

                while let Some((field, value)) = map.next_entry::<DisplayField, serde_yaml::Value>()? {
                    Self::apply_field(
                        field,
                        value,
                        &mut name,
                        &mut primary,
                        &mut mode,
                        &mut scale,
                        &mut transform,
                        &mut position,
                    )?;
                }

                Ok(DisplayConfig {
                    name: name.ok_or_else(|| de::Error::missing_field("name"))?,
                    primary: primary.unwrap_or(false),
                    mode: mode.ok_or_else(|| de::Error::missing_field("mode"))?,
                    scale: scale.ok_or_else(|| de::Error::missing_field("scale"))?,
                    transform: transform.ok_or_else(|| de::Error::missing_field("transform"))?,
                    position: position.ok_or_else(|| de::Error::missing_field("position"))?,
                })
            }
        }

        deserializer.deserialize_any(DisplayConfigVisitor)
    }
}

/// Структуры описания YAML-файла.
#[derive(Debug, Deserialize)]
struct RawConfig {
    elements: RawElements,
    /// Путь к CSS-файлу. Поле необязательное.
    #[serde(default)]
    stylesheet: Option<String>,
    /// Список дисплеев. Поле необязательное.
    #[serde(default)]
    displays: Vec<RawDisplayWrapper>,
}

#[derive(Debug, Deserialize)]
struct RawElements {
    #[serde(flatten)]
    positions: HashMap<ElementPos, Option<Vec<ElementEntry>>>,
}

/// Один элемент бара: тип и необязательная команда.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ElementSpec {
    /// Тип виджета.
    pub kind: ElementType,
    /// Необязательная команда, выполняемая при клике.
    pub command: Option<String>,
}

/// Результат парсинга конфигурации.
#[derive(Debug, Clone, PartialEq)]
pub struct Config {
    /// Элементы, сгруппированные по позиции на баре.
    pub elements: HashMap<ElementPos, Vec<ElementSpec>>,
    /// Абсолютный путь к CSS-файлу, если он задан.
    pub stylesheet: Option<PathBuf>,
    /// Настройки дисплеев.
    pub displays: Vec<DisplayConfig>,
}

/// "None", "" и null означают "значения нет".
fn normalize(value: Option<String>) -> Option<String> {
    value
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty() && !s.eq_ignore_ascii_case("none"))
}

/// Раскрывает "~/", относительные пути считает от каталога конфига.
fn resolve_path(raw: &str, config_dir: &Path) -> PathBuf {
    if let Some(rest) = raw.strip_prefix("~/") {
        let home = std::env::var("HOME").unwrap_or_else(|_| ".".to_string());
        return Path::new(&home).join(rest);
    }
    let path = Path::new(raw);
    if path.is_absolute() {
        path.to_path_buf()
    } else {
        config_dir.join(path)
    }
}

/// Время последнего изменения файла. `None`, если файла нет или он недоступен.
pub fn modified_time(path: &Path) -> Option<SystemTime> {
    fs::metadata(path).and_then(|m| m.modified()).ok()
}

/// Создаёт файл (и недостающие родительские каталоги), если его нет.
fn ensure_file(path: &Path) -> Result<()> {
    if path.exists() {
        return Ok(());
    }

    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)
            .with_context(|| format!("cannot create {}", parent.display()))?;
    }

    fs::write(path, "")
        .with_context(|| format!("cannot write {}", path.display()))
}

/// Парсер конфигурации.
pub struct Parser {
    config_dir: PathBuf,
    file_path: PathBuf,
}

impl Default for Parser {
    fn default() -> Self {
        Self::new()
    }
}

impl Parser {
    /// Создаёт парсер со стандартным расположением конфига:
    /// `~/.config/barricade/config.bst`.
    pub fn new() -> Self {
        let home = std::env::var("HOME").unwrap_or_else(|_| ".".to_string());
        let config_dir = Path::new(&home).join(".config/barricade");
        let file_path = config_dir.join("config.bst");
        Self { config_dir, file_path }
    }

    /// Возвращает путь к файлу конфига (нужен для слежения за изменениями).
    pub fn config_path(&self) -> &Path {
        &self.file_path
    }

    /// Читает файл (создавая его при отсутствии) и разбирает в [`Config`].
    pub fn parse(&self) -> Result<Config> {
        let raw = self.read()?;
        let parsed = self.parse_str(&raw)?;

        if let Some(css) = &parsed.stylesheet {
            ensure_file(css)?;
        }

        Ok(parsed)
    }

    /// Разбирает строку с YAML-содержимым в [`Config`].
    pub fn parse_str(&self, raw: &str) -> Result<Config> {
        let config: RawConfig = serde_yaml::from_str(raw)
            .with_context(|| format!("failed to parse {}", self.file_path.display()))?;

        let mut elements = HashMap::new();
        for (pos, entries) in config.elements.positions {
            if let Some(entries) = entries {
                let specs = entries
                    .into_iter()
                    .flat_map(ElementEntry::into_specs)
                    .collect();
                elements.insert(pos, specs);
            }
        }

        let stylesheet = normalize(config.stylesheet)
            .map(|s| resolve_path(&s, &self.config_dir));

        let displays = config.displays.into_iter().map(|d| d.display).collect();

        Ok(Config {
            elements,
            stylesheet,
            displays,
        })
    }

    /// Читает содержимое файла конфига, создавая каталог и файл по умолчанию
    /// при необходимости.
    fn read(&self) -> Result<String> {
        if !self.config_dir.exists() {
            fs::create_dir_all(&self.config_dir)
                .with_context(|| format!("cannot create {}", self.config_dir.display()))?;
        }

        if !self.file_path.exists() {
            fs::write(&self.file_path, DEFAULT_CONFIG)
                .with_context(|| format!("cannot write {}", self.file_path.display()))?;
        }

        fs::read_to_string(&self.file_path)
            .with_context(|| format!("cannot read {}", self.file_path.display()))
    }
}
