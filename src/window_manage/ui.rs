use gtk::prelude::*;
use std::rc::Rc;
use std::cell::RefCell;
use crate::widget_manage::widget::WidgetTrait;
pub trait UiTemplate {
    fn new(window: &gtk::ApplicationWindow, app: &gtk::Application) -> Result<Self, Box<dyn std::error::Error>> where Self: Sized;
    fn create_container(css_class: String, window: &gtk::ApplicationWindow) -> gtk::Grid{
        let main_container = gtk::Grid::new();
        main_container.set_column_homogeneous(true);
        main_container.set_hexpand(true);
        main_container.style_context().add_class(&css_class);
        window.add(&main_container);
        main_container
    }
    fn add_timeout(delay_ms: u64,items: Vec<Rc<RefCell<dyn WidgetTrait>>>){
        gtk::glib::timeout_add_local(std::time::Duration::from_millis(500), move || {
            for item in &items {
                item.borrow_mut().update();
            }
            gtk::glib::ControlFlow::Continue
        });
    }
}
