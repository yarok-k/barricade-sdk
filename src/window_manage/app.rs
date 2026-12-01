use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::time::Duration;

use crate::widget_manage::parcer::{DisplayConfig, Parser};
use css_loader::StyleWatcher;
use gtk::prelude::*;
use gtk::{gdk, glib, Application, ApplicationWindow};

mod css_loader;

const REVEAL_DURATION_MS: u32 = 250;

/// Поведение окна: либо статус-бар на выбранных мониторах, либо попап с анимацией.
pub enum WindowKind<FBar, FPopup>
where
    FBar: Fn(&ApplicationWindow, &Application, Option<&DisplayConfig>) + 'static,
    FPopup: Fn(&ApplicationWindow, &Application) + 'static,
{
    Bar {
        build_ui: FBar,
        match_display: Option<fn(&gdk::Monitor, &[DisplayConfig]) -> Option<&DisplayConfig>>,
    },
    Popup {
        build_ui: FPopup,
        reveal_duration_ms: u32,
    },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Anchor {
    TopRight,
    TopFulscreen,
    Top,
    TopLet,
    Left,
    LeftFulscreen,
    BottomLeft,
    Bottom,
    BottomFulscreen,
    BottomRight,
    Right,
    RightFulscreen,
}

impl Anchor {
    /// Применяет якоря, отступы и `exclusive_zone` к `ApplicationWindow`.
    pub fn apply_to_window(
        self,
        win: &ApplicationWindow,
        layer: gtk_layer_shell::Layer,
        exclusive_zone: i32,
        margin: i32,
    ) {
        use gtk_layer_shell::Edge;

        gtk_layer_shell::init_for_window(win);
        gtk_layer_shell::set_layer(win, layer);

        for edge in [Edge::Top, Edge::Bottom, Edge::Left, Edge::Right] {
            gtk_layer_shell::set_anchor(win, edge, false);
            gtk_layer_shell::set_margin(win, edge, 0);
        }

        match self {
            Anchor::TopFulscreen => {
                gtk_layer_shell::set_anchor(win, Edge::Top, true);
                gtk_layer_shell::set_anchor(win, Edge::Left, true);
                gtk_layer_shell::set_anchor(win, Edge::Right, true);
                gtk_layer_shell::set_margin(win, Edge::Top, margin);
                gtk_layer_shell::set_margin(win, Edge::Left, margin);
                gtk_layer_shell::set_margin(win, Edge::Right, margin);
                gtk_layer_shell::set_exclusive_zone(win, exclusive_zone);
            }
            Anchor::BottomFulscreen => {
                gtk_layer_shell::set_anchor(win, Edge::Bottom, true);
                gtk_layer_shell::set_anchor(win, Edge::Left, true);
                gtk_layer_shell::set_anchor(win, Edge::Right, true);
                gtk_layer_shell::set_margin(win, Edge::Bottom, margin);
                gtk_layer_shell::set_margin(win, Edge::Left, margin);
                gtk_layer_shell::set_margin(win, Edge::Right, margin);
                gtk_layer_shell::set_exclusive_zone(win, exclusive_zone);
            }
            Anchor::LeftFulscreen => {
                gtk_layer_shell::set_anchor(win, Edge::Left, true);
                gtk_layer_shell::set_anchor(win, Edge::Top, true);
                gtk_layer_shell::set_anchor(win, Edge::Bottom, true);
                gtk_layer_shell::set_margin(win, Edge::Left, margin);
                gtk_layer_shell::set_margin(win, Edge::Top, margin);
                gtk_layer_shell::set_margin(win, Edge::Bottom, margin);
                gtk_layer_shell::set_exclusive_zone(win, exclusive_zone);
            }
            Anchor::RightFulscreen => {
                gtk_layer_shell::set_anchor(win, Edge::Right, true);
                gtk_layer_shell::set_anchor(win, Edge::Top, true);
                gtk_layer_shell::set_anchor(win, Edge::Bottom, true);
                gtk_layer_shell::set_margin(win, Edge::Right, margin);
                gtk_layer_shell::set_margin(win, Edge::Top, margin);
                gtk_layer_shell::set_margin(win, Edge::Bottom, margin);
                gtk_layer_shell::set_exclusive_zone(win, exclusive_zone);
            }
            Anchor::Top => {
                gtk_layer_shell::set_anchor(win, Edge::Top, true);
                gtk_layer_shell::set_margin(win, Edge::Top, margin);
            }
            Anchor::Bottom => {
                gtk_layer_shell::set_anchor(win, Edge::Bottom, true);
                gtk_layer_shell::set_margin(win, Edge::Bottom, margin);
            }
            Anchor::Left => {
                gtk_layer_shell::set_anchor(win, Edge::Left, true);
                gtk_layer_shell::set_margin(win, Edge::Left, margin);
            }
            Anchor::Right => {
                gtk_layer_shell::set_anchor(win, Edge::Right, true);
                gtk_layer_shell::set_margin(win, Edge::Right, margin);
            }
            Anchor::TopLet => {
                gtk_layer_shell::set_anchor(win, Edge::Top, true);
                gtk_layer_shell::set_anchor(win, Edge::Left, true);
                gtk_layer_shell::set_margin(win, Edge::Top, margin);
                gtk_layer_shell::set_margin(win, Edge::Left, margin);
            }
            Anchor::TopRight => {
                gtk_layer_shell::set_anchor(win, Edge::Top, true);
                gtk_layer_shell::set_anchor(win, Edge::Right, true);
                gtk_layer_shell::set_margin(win, Edge::Top, margin);
                gtk_layer_shell::set_margin(win, Edge::Right, margin);
            }
            Anchor::BottomLeft => {
                gtk_layer_shell::set_anchor(win, Edge::Bottom, true);
                gtk_layer_shell::set_anchor(win, Edge::Left, true);
                gtk_layer_shell::set_margin(win, Edge::Bottom, margin);
                gtk_layer_shell::set_margin(win, Edge::Left, margin);
            }
            Anchor::BottomRight => {
                gtk_layer_shell::set_anchor(win, Edge::Bottom, true);
                gtk_layer_shell::set_anchor(win, Edge::Right, true);
                gtk_layer_shell::set_margin(win, Edge::Bottom, margin);
                gtk_layer_shell::set_margin(win, Edge::Right, margin);
            }
        }
    }
}

/// Оценка совпадения `gdk::Monitor` с записью `DisplayConfig`.
fn match_score(monitor: &gdk::Monitor, cfg: &DisplayConfig) -> Option<u8> {
    let mut score: u8 = 0;

    let model = monitor.model();
    let manufacturer = monitor.manufacturer();

    let model_match = model
        .as_deref()
        .map(|m| !m.is_empty() && cfg.name.contains(m))
        .unwrap_or(false);
    let mfg_match = manufacturer
        .as_deref()
        .map(|m| !m.is_empty() && cfg.name.contains(m))
        .unwrap_or(false);

    if model_match {
        score += 4;
    }
    if mfg_match {
        score += 2;
    }

    let geom = monitor.geometry();
    let pos_match = geom.x() == cfg.position[0] && geom.y() == cfg.position[1];
    if pos_match {
        score += 3;
    }

    // Учитываем поворот 90/270 при сверке разрешения из `mode`
    let res_part = cfg.mode.split('@').next().unwrap_or("");
    if let Some((w_str, h_str)) = res_part.split_once('x') {
        if let (Ok(w), Ok(h)) = (w_str.parse::<i32>(), h_str.parse::<i32>()) {
            let rotated_90_270 = matches!(
                cfg.transform.as_str(),
                "90" | "270" | "flipped-90" | "flipped-270"
            );
            let (exp_w, exp_h) = if rotated_90_270 { (h, w) } else { (w, h) };
            if geom.width() == exp_w && geom.height() == exp_h {
                score += 2;
            }
        }
    }

    if monitor.is_primary() == cfg.primary {
        score += 1;
    }

    let geom_ok = pos_match && score >= 5;
    if model_match || geom_ok {
        Some(score)
    } else {
        None
    }
}

/// Находит наиболее подходящую конфигурацию дисплея из `displays` для `monitor`.
pub fn find_display_for_monitor<'a>(
    monitor: &gdk::Monitor,
    displays: &'a [DisplayConfig],
) -> Option<&'a DisplayConfig> {
    displays
        .iter()
        .filter_map(|cfg| match_score(monitor, cfg).map(|s| (s, cfg)))
        .max_by_key(|(s, _)| *s)
        .map(|(_, cfg)| cfg)
}

/// Подбирает `Anchor` на основе настроек найденного `DisplayConfig`.
pub fn anchor_for_display(display_cfg: Option<&DisplayConfig>, fallback: Anchor) -> Anchor {
    match display_cfg {
        Some(cfg) if cfg.primary => Anchor::TopFulscreen,
        Some(_) => fallback,
        None => fallback,
    }
}

/// Обёртка над `gtk::Application`, чтобы не дублировать lifecycle и `StyleWatcher`.
pub struct BarricadeApp {
    pub app: Application,
}

impl BarricadeApp {
    pub fn new(app_id: &str, handles_command_line: bool) -> Self {
        let mut builder = Application::builder().application_id(app_id);
        if handles_command_line {
            builder = builder.flags(gtk::gio::ApplicationFlags::HANDLES_COMMAND_LINE);
        }
        let app = builder.build();

        app.connect_startup(|_| {
            let watcher = Rc::new(RefCell::new(StyleWatcher::new()));
            glib::timeout_add_local(Duration::from_millis(500), move || {
                watcher.borrow_mut().tick();
                glib::ControlFlow::Continue
            });
        });

        Self { app }
    }

    /// Запускает режим статус-бара с пересборкой окон и реакцией на подключение мониторов.
    pub fn run_bar<F>(
        self,
        update_flag: bool,
        default_anchor: Anchor,
        build_ui: F,
    ) -> anyhow::Result<()>
    where
        F: Fn(&ApplicationWindow, &Application, Option<&DisplayConfig>) + Clone + 'static,
    {
        let monitor_hooked = Rc::new(Cell::new(false));
        let build_ui_act = build_ui.clone();
        let hook_act = Rc::clone(&monitor_hooked);

        self.app.connect_activate(move |app| {
            rebuild_bar_windows(app, default_anchor, &build_ui_act);

            if !hook_act.get() {
                hook_act.set(true);
                if let Some(display) = gdk::Display::default() {
                    let app_clone = app.clone();
                    let build_ui_mon = build_ui_act.clone();
                    display.connect_monitor_added(move |_, monitor| {
                        let cfg_displays =
                            Parser::new().parse().map(|c| c.displays).unwrap_or_default();
                        let matched = find_display_for_monitor(monitor, &cfg_displays);
                        if cfg_displays.is_empty() || matched.is_some() {
                            let anchor = anchor_for_display(matched, default_anchor);
                            create_bar_window(&app_clone, monitor, matched, anchor, &build_ui_mon);
                        }
                    });
                }
            }
        });

        if update_flag {
            self.app.register(None::<&gio::Cancellable>)?;
            if self.app.is_remote() {
                self.app.activate();
                return Ok(());
            }
        }

        self.app.run();
        Ok(())
    }

    /// Запускает режим попапа с toggle-поведением по команде и плавным закрытием через `Revealer`.
    pub fn run_popup<F, P>(
        self,
        anchor: Anchor,
        parse_toggle: P,
        build_ui: F,
    ) -> anyhow::Result<()>
    where
        P: Fn(Vec<glib::GString>) -> Result<bool, glib::Error> + 'static,
        F: Fn(&ApplicationWindow, &Application) + Clone + 'static,
    {
        self.app.connect_command_line(move |app, cmd| {
            let switch = match parse_toggle(cmd.arguments()) {
                Ok(s) => s,
                Err(e) => {
                    if e.use_stderr() {
                        eprintln!("{e}");
                        return 1;
                    }
                    println!("{e}");
                    return 0;
                }
            };

            let running = !app.windows().is_empty();
            if switch && running {
                for win in app.windows() {
                    win.close();
                }
            } else if !running {
                create_popup_window(app, anchor, REVEAL_DURATION_MS, &build_ui);
            }
            0
        });

        self.app.run();
        Ok(())
    }
}

fn create_bar_window<F>(
    app: &Application,
    monitor: &gdk::Monitor,
    display_cfg: Option<&DisplayConfig>,
    anchor: Anchor,
    build_ui: &F,
) where
    F: Fn(&ApplicationWindow, &Application, Option<&DisplayConfig>),
{
    let win = ApplicationWindow::builder()
        .application(app)
        .decorated(false)
        .build();

    anchor.apply_to_window(&win, gtk_layer_shell::Layer::Top, 35, 0);
    gtk_layer_shell::set_monitor(&win, monitor);
    gtk_layer_shell::set_margin(&win, gtk_layer_shell::Edge::Bottom, 10);

    build_ui(&win, app, display_cfg);
    win.show_all();
}

fn rebuild_bar_windows<F>(app: &Application, default_anchor: Anchor, build_ui: &F)
where
    F: Fn(&ApplicationWindow, &Application, Option<&DisplayConfig>),
{
    for win in app.windows() {
        win.close();
    }

    let Some(display) = gdk::Display::default() else {
        eprintln!("Could not get default display");
        return;
    };

    let cfg_displays = Parser::new().parse().map(|c| c.displays).unwrap_or_default();

    for i in 0..display.n_monitors() {
        if let Some(monitor) = display.monitor(i) {
            let matched = find_display_for_monitor(&monitor, &cfg_displays);
            if cfg_displays.is_empty() || matched.is_some() {
                let anchor = anchor_for_display(matched, default_anchor);
                create_bar_window(app, &monitor, matched, anchor, build_ui);
            }
        }
    }
}

#[derive(Clone, Copy, PartialEq)]
enum CloseState {
    Open,
    Closing,
    Done,
}

fn create_popup_window<F>(app: &Application, anchor: Anchor, reveal_ms: u32, build_ui: &F)
where
    F: Fn(&ApplicationWindow, &Application),
{
    let win = ApplicationWindow::builder()
        .application(app)
        .decorated(false)
        .build();

    win.set_app_paintable(true);
    if let Some(visual) = gdk::Screen::default().and_then(|s| s.rgba_visual()) {
        win.set_visual(Some(&visual));
    }

    anchor.apply_to_window(&win, gtk_layer_shell::Layer::Overlay, 0, 10);
    gtk_layer_shell::set_keyboard_interactivity(&win, true);

    build_ui(&win, app);

    let revealer = gtk::Revealer::new();
    revealer.set_transition_type(gtk::RevealerTransitionType::SlideDown);
    revealer.set_transition_duration(reveal_ms);
    revealer.set_reveal_child(false);

    if let Some(child) = win.child() {
        win.remove(&child);
        revealer.add(&child);
    }
    win.add(&revealer);

    let state = Rc::new(Cell::new(CloseState::Open));

    win.connect_delete_event({
        let revealer = revealer.clone();
        let state = state.clone();
        move |_, _| match state.get() {
            CloseState::Done => glib::Propagation::Proceed,
            CloseState::Closing => glib::Propagation::Stop,
            CloseState::Open => {
                if !revealer.is_child_revealed() {
                    return glib::Propagation::Proceed;
                }
                state.set(CloseState::Closing);
                revealer.set_reveal_child(false);
                glib::Propagation::Stop
            }
        }
    });

    revealer.connect_child_revealed_notify({
        let win = win.clone();
        let state = state.clone();
        move |revealer| {
            if state.get() == CloseState::Closing && !revealer.is_child_revealed() {
                state.set(CloseState::Done);
                win.close();
            }
        }
    });

    win.connect_key_press_event(|win, event| {
        if event.keyval() == gdk::keys::constants::Escape {
            win.close();
            glib::Propagation::Stop
        } else {
            glib::Propagation::Proceed
        }
    });

    win.connect_focus_out_event(|win, _| {
        win.close();
        glib::Propagation::Proceed
    });

    win.show_all();

    glib::idle_add_local_once(move || {
        revealer.set_reveal_child(true);
    });
}
