use niri_ipc::socket::Socket;
use niri_ipc::{Action, KeyboardLayouts, LayoutSwitchTarget, Request, Response};
use std::cell::RefCell;

// Модуль `layout` предоставляет API для работы с раскладками клавиатуры
// композитора niri через его IPC-сокет.
//
// Позволяет:
// - получать список доступных раскладок;
// - получать текущую активную раскладку и её двухбуквенное обозначение;
// - переключаться на выбранную раскладку по имени.
//
// Все запросы выполняются через `niri_ipc` (dbus/сокет niri).


pub struct Layout{
     pub layouts: Vec<String>,
     pub currend_layout: String,
     pub current_layout_short: String,
}

#[derive(Debug, Clone)]
pub struct LayoutNiri{
}

impl LayoutNiri {
    /// Загружает текущую раскладку из IPC в структуру.
    ///
    /// Обновляет [`LayoutLib::layout`], [`LayoutLib::layout_short`] и
    /// [`LayoutLib::layouts`].
    pub fn get_layout() -> Result<Layout, anyhow::Error> {
        let current = Self::query_layouts()?
            .names
            .get(Self::query_layouts()?.current_idx as usize)
            .cloned()
            .ok_or_else(|| anyhow::anyhow!("current_idx out of range"))?;
        Ok(Layout { layouts: Self::query_layouts()?.names, currend_layout: current.clone(), current_layout_short: current.chars().take(2).collect() })
    }
    /// Техническая функция: запрашивает список раскладок у niri через IPC.
    fn query_layouts() -> Result<KeyboardLayouts, anyhow::Error> {
        let mut socket = Socket::connect()?;
        let reply = socket.send(Request::KeyboardLayouts)?;
        match reply.map_err(|e| anyhow::anyhow!("niri error: {e}"))? {
            Response::KeyboardLayouts(kb) => Ok(kb),
            other => Err(anyhow::anyhow!("Unexpected response: {other:?}")),
        }
    }

    /// Устанавливает конкретную раскладку по её имени.
    ///
    /// Ищет раскладку по имени в текущем списке [`LayoutNiri::layouts`] и
    /// переключается на неё через запрос `Action::SwitchLayout` в niri.
    ///
    /// # Ошибки
    ///
    /// Возвращает `Err`, если раскладка с таким именем не найдена в списке
    /// или niri вернул ошибку при переключении.
    #[allow(dead_code)]
    pub fn set_layout(layout_mut: &str) -> Result<(), anyhow::Error> {
        let idx = Self::get_layout()?.layouts
            .iter()
            .position(|l| l == layout_mut)
            .ok_or_else(|| {
                anyhow::anyhow!("Layout not found")
            })?;

        let mut socket = Socket::connect()?;
        let reply = socket.send(Request::Action(Action::SwitchLayout {
            layout: LayoutSwitchTarget::Index(idx as u8),
        }))?;
        reply.map_err(|e| anyhow::anyhow!("niri error: {e}"))?;
        Ok(())
    }
}
