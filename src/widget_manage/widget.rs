use anyhow::Result;
use gtk::prelude::*;

// Трейт `WidgetTrait` определяет общий интерфейс, который должен реализовать
// каждый виджет статус-бара Barricade.
//
// Виджет odpowiadaет за:
// - создание своего GTK-контейнера и кнопки-триггера (`new`);
// - обновление своего содержимого (`update`);
// - обработку кликов по кнопке (`attach_click_command`).
//
// Метод `make_trigger` создаёт стандартную кнопку-триггер со стилем
// `barricade_statusbar_button`.

/// Общий интерфейс виджета статус-бара.
///
/// Каждый конкретный виджет (часы, аудио, сеть, батарея и т.д.) должен
/// реализовать этот трейт.
pub trait ActionWidgetTrait{
    /// Создаёт новый экземпляр виджета.
    ///
    /// `popup` — необязательная команда или путь, открываемый при клике
    /// по кнопке виджета.
    fn new(action: Option<String>) -> Result<Self> where Self: Sized;

    /// Обновляет содержимое виджета (например, перечитывает данные системы).
    ///
    /// Вызывается периодически для актуализации отображаемой информации.
    fn update(&mut self) -> Result<()>;

    /// Создаёт стандартную кнопку-триггер и её контейнер.
    ///
    /// Возвращает кортеж `(контейнер, кнопка)`. Кнопке добавляется CSS-класс
    /// `barricade_statusbar_button`.
    fn make_trigger() -> (gtk::Box, gtk::Button) {
        let container = gtk::Box::new(gtk::Orientation::Horizontal, 0);
        let trigger = gtk::Button::new();
        trigger.style_context().add_class("barricade_statusbar_button");
        trigger.add(&container);
        (container, trigger)
    }

    /// Прикрепляет обработчик клика к кнопке.
    ///
    /// При клике команда `command` выполняется через `std::process::Command`.
    /// Если команда `None`, обработчик не устанавливается.
    fn attach_click_command(trigger: &gtk::Button, command: Option<String>) {
        let Some(cmd) = command else { return };
        trigger.connect_clicked(move |_| {
            let mut parts = cmd.split_whitespace();
            let Some(program) = parts.next() else { return };

            if let Err(e) = std::process::Command::new(program).args(parts).spawn() {
                eprintln!("Не удалось запустить {}: {}", cmd, e);
            }
        });
    }
}

pub trait WidgetTrait{
    /// Создаёт новый экземпляр виджета.
    ///
    /// `popup` — необязательная команда или путь, открываемый при клике
    /// по кнопке виджета.
    fn new() -> Result<Self> where Self: Sized;

    /// Обновляет содержимое виджета (например, перечитывает данные системы).
    ///
    /// Вызывается периодически для актуализации отображаемой информации.
    fn update(&mut self) -> Result<()>;
}
