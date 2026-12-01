use std::cell::{Cell, RefCell};
use std::ffi::OsString;
use std::rc::Rc;
use std::time::Duration;

use crate::widget_manage::parcer::{DisplayConfig, Parser};
use crate::window_manage::css_loader::StyleWatcher;
use gtk::prelude::*;
use gtk::{gdk, glib, Application, ApplicationWindow};
use gtk_layer_shell::Layer;

const REVEAL_DURATION_MS: u32 = 250;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum AppType {
    Popup,
    Panel,
    DeadlessPopup,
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
    Fulscreen,
}

impl Anchor {
    /// Применяет якоря, отступы, слой и `exclusive_zone` к `ApplicationWindow`.
    pub fn apply_to_window(
        self,
        win: &ApplicationWindow,
        layer: Layer,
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
            Anchor::Fulscreen => {
                gtk_layer_shell::set_anchor(win, Edge::Top, true);
                gtk_layer_shell::set_anchor(win, Edge::Left, true);
                gtk_layer_shell::set_anchor(win, Edge::Right, true);
                gtk_layer_shell::set_anchor(win, Edge::Bottom, true);
            }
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

/// Подбирает `Anchor` для монитора с учётом найденного `DisplayConfig` и статичного крепления приложения.
pub fn anchor_for_display(display_cfg: Option<&DisplayConfig>, app_anchor: Anchor) -> Anchor {
    match display_cfg {
        Some(_) => app_anchor,
        None => app_anchor,
    }
}

/// Обёртка над `gtk::Application` с единым lifecycle, `StyleWatcher`, `AppType`, слоем `Layer` и креплением `Anchor`.
pub struct BarricadeApp {
    pub app: Application,
    pub kind: AppType,
    pub layer: Layer,
    pub anchor: Anchor,
    pub margin: i32,
}

impl BarricadeApp {
    pub fn new(app_id: &str, kind: AppType, layer: Layer, anchor: Anchor, margin: i32) -> Self {
        let handles_command_line = matches!(kind, AppType::Popup | AppType::DeadlessPopup);
        let mut builder = Application::builder().application_id(app_id);
        if handles_command_line {
            builder = builder.flags(gtk::gio::ApplicationFlags::HANDLES_COMMAND_LINE);
        }
        let app = builder.build();

        let is_deadless = kind == AppType::DeadlessPopup;
        app.connect_startup(move |app| {
            if is_deadless {
                app.hold();
            }

            let watcher = Rc::new(RefCell::new(StyleWatcher::new()));
            glib::timeout_add_local(Duration::from_millis(500), move || {
                watcher.borrow_mut().tick();
                glib::ControlFlow::Continue
            });
        });

        Self {
            app,
            kind,
            layer,
            anchor,
            margin
        }
    }

    /// Режим панели (`AppType::Panel`): создаёт окна на подходящих мониторах и следит за hotplug.
    pub fn run_panel<F>(self, update_flag: bool, build_ui: F) -> anyhow::Result<()>
    where
        F: Fn(&ApplicationWindow, &Application, Option<&DisplayConfig>) + Clone + 'static,
    {
        let layer = self.layer;
        let anchor = self.anchor;
        let margin = self.margin;
        let monitor_hooked = Rc::new(Cell::new(false));
        let build_ui_act = build_ui.clone();
        let hook_act = Rc::clone(&monitor_hooked);

        self.app.connect_activate(move |app| {
            rebuild_panel_windows(app, layer, anchor,margin.clone(), &build_ui_act);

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
                            let resolved_anchor = anchor_for_display(matched, anchor);
                            create_panel_window(
                                &app_clone,
                                monitor,
                                matched,
                                layer,
                                resolved_anchor,
                                &build_ui_mon,
                                margin,
                            );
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

    /// Обычный toggle-попап (`AppType::Popup`): открывает/закрывает окно с `Revealer` по команде.
    pub fn run_popup<F, P, E>(self, parse_toggle: P, build_ui: F) -> anyhow::Result<()>
    where
        E: std::fmt::Display,
        P: Fn(Vec<OsString>) -> Result<bool, E> + 'static,
        F: Fn(&ApplicationWindow, &Application) + Clone + 'static,
    {
        let layer = self.layer;
        let anchor = self.anchor;
        let margin = self.margin;

        self.app.connect_command_line(move |app, cmd| {
            let switch = match parse_toggle(cmd.arguments()) {
                Ok(s) => s,
                Err(e) => {
                    eprintln!("{e}");
                    return 1;
                }
            };

            let running = !app.windows().is_empty();
            if switch && running {
                for win in app.windows() {
                    win.close();
                }
            } else if !running {
                create_popup_window(app, layer, anchor, REVEAL_DURATION_MS, &build_ui,margin);
            }
            0
        });

        self.app.run();
        Ok(())
    }

    /// Бессмертный попап-демон (`AppType::DeadlessPopup`):
    /// - запускает `backend` (фоновый сервер/воркер и возвращает общее состояние `S`);
    /// - поднимает постоянные окна (`build_monitor_ui`) на мониторах и при `monitor_added`;
    /// - по флагу в `command_line` переключает всплывающее окно (`build_popup_ui`).
    pub fn run_deadless_popup<S, B, P, E, FMon, FPop>(
        self,
        backend: B,
        parse_toggle: P,
        build_monitor_ui: FMon,
        build_popup_ui: FPop,
    ) -> anyhow::Result<()>
    where
        S: Clone + 'static,
        E: std::fmt::Display,
        B: FnOnce(&Application) -> anyhow::Result<S> + 'static,
        P: Fn(Vec<OsString>) -> Result<bool, E> + 'static,
        FMon: Fn(&ApplicationWindow, &Application, &gdk::Monitor, Option<&DisplayConfig>, S)
            + Clone
            + 'static,
        FPop: Fn(&ApplicationWindow, &Application, S) -> anyhow::Result<()> + Clone + 'static,
    {
        let layer = self.layer;
        let anchor = self.anchor;
        let state_slot: Rc<RefCell<Option<S>>> = Rc::new(RefCell::new(None));
        let monitors_initialized = Rc::new(Cell::new(false));
        let popup_slot: Rc<RefCell<Option<ApplicationWindow>>> = Rc::new(RefCell::new(None));

        let backend_opt = Rc::new(RefCell::new(Some(backend)));
        let state_startup = Rc::clone(&state_slot);
        let backend_startup = Rc::clone(&backend_opt);

        self.app.connect_startup(move |app| {
            if let Some(run_backend) = backend_startup.borrow_mut().take() {
                match run_backend(app) {
                    Ok(st) => *state_startup.borrow_mut() = Some(st),
                    Err(e) => eprintln!("backend startup failed: {e:#}"),
                }
            }
        });

        let state_cmd = Rc::clone(&state_slot);
        let init_cmd = Rc::clone(&monitors_initialized);
        let popup_cmd = Rc::clone(&popup_slot);
        let margin = self.margin;

        self.app.connect_command_line(move |app, cmd| {
            let Some(state) = state_cmd.borrow().clone() else {
                eprintln!("backend state is not initialized");
                return 1;
            };

            if !init_cmd.get() {
                init_cmd.set(true);
                init_deadless_monitor_windows(
                    app,
                    layer,
                    anchor,
                    state.clone(),
                    &build_monitor_ui,
                    margin
                );
            }

            let switch = match parse_toggle(cmd.arguments()) {
                Ok(s) => s,
                Err(e) => {
                    eprintln!("{e}");
                    return 1;
                }
            };

            if switch {
                toggle_deadless_popup(
                    app,
                    layer,
                    anchor,
                    REVEAL_DURATION_MS,
                    &popup_cmd,
                    state,
                    &build_popup_ui,
                );
            }

            0
        });

        self.app.run();
        Ok(())
    }
}

fn create_panel_window<F>(
    app: &Application,
    monitor: &gdk::Monitor,
    display_cfg: Option<&DisplayConfig>,
    layer: Layer,
    anchor: Anchor,
    build_ui: &F,
    margin: i32
) where
    F: Fn(&ApplicationWindow, &Application, Option<&DisplayConfig>),
{
    let win = ApplicationWindow::builder()
        .application(app)
        .decorated(false)
        .build();

    anchor.apply_to_window(&win, layer, 35, margin);
    gtk_layer_shell::set_monitor(&win, monitor);
    build_ui(&win, app, display_cfg);
    win.show_all();
}

fn rebuild_panel_windows<F>(app: &Application, layer: Layer, app_anchor: Anchor, margin: i32, build_ui: &F)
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
                let anchor = anchor_for_display(matched, app_anchor);
                create_panel_window(app, &monitor, matched, layer, anchor, build_ui,margin);
            }
        }
    }
}

fn init_deadless_monitor_windows<S, FMon>(
    app: &Application,
    layer: Layer,
    app_anchor: Anchor,
    state: S,
    build_monitor_ui: &FMon,
    margin: i32,
) where
    S: Clone + 'static,
    FMon: Fn(&ApplicationWindow, &Application, &gdk::Monitor, Option<&DisplayConfig>, S)
        + Clone
        + 'static,
{
    let Some(display) = gdk::Display::default() else {
        eprintln!("Could not get default display");
        return;
    };

    let cfg_displays = Parser::new().parse().map(|c| c.displays).unwrap_or_default();

    for i in 0..display.n_monitors() {
        if let Some(monitor) = display.monitor(i) {
            let matched = find_display_for_monitor(&monitor, &cfg_displays);
            if cfg_displays.is_empty() || matched.is_some() {
                let anchor = anchor_for_display(matched, app_anchor);
                create_deadless_monitor_window(
                    app,
                    &monitor,
                    matched,
                    layer,
                    anchor,
                    state.clone(),
                    build_monitor_ui,
                    margin,
                );
            }
        }
    }

    let app_clone = app.clone();
    let build_mon_clone = build_monitor_ui.clone();
    display.connect_monitor_added(move |_, monitor| {
        let cfg_displays = Parser::new().parse().map(|c| c.displays).unwrap_or_default();
        let matched = find_display_for_monitor(monitor, &cfg_displays);
        if cfg_displays.is_empty() || matched.is_some() {
            let anchor = anchor_for_display(matched, app_anchor);
            create_deadless_monitor_window(
                &app_clone,
                monitor,
                matched,
                layer,
                anchor,
                state.clone(),
                &build_mon_clone,
                margin,
            );
        }
    });
}

fn create_deadless_monitor_window<S, FMon>(
    app: &Application,
    monitor: &gdk::Monitor,
    display_cfg: Option<&DisplayConfig>,
    layer: Layer,
    anchor: Anchor,
    state: S,
    build_monitor_ui: &FMon,
    margin:i32
) where
    FMon: Fn(&ApplicationWindow, &Application, &gdk::Monitor, Option<&DisplayConfig>, S),
{
    let win = ApplicationWindow::builder()
        .application(app)
        .decorated(false)
        .build();

    anchor.apply_to_window(&win, layer, 0, margin);
    gtk_layer_shell::set_monitor(&win, monitor);

    build_monitor_ui(&win, app, monitor, display_cfg, state);
    win.show_all();
}

#[derive(Clone, Copy, PartialEq)]
enum CloseState {
    Open,
    Closing,
    Done,
}

fn attach_revealer_and_close_handlers(
    win: &ApplicationWindow,
    reveal_ms: u32,
    animated_close: bool,
) {
    let revealer = gtk::Revealer::new();
    revealer.set_transition_type(gtk::RevealerTransitionType::SlideDown);
    revealer.set_transition_duration(reveal_ms);
    revealer.set_reveal_child(false);

    if let Some(child) = win.child() {
        win.remove(&child);
        revealer.add(&child);
    }
    win.add(&revealer);

    if animated_close {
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
    }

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

fn create_popup_window<F>(
    app: &Application,
    layer: Layer,
    anchor: Anchor,
    reveal_ms: u32,
    build_ui: &F,
    margin: i32,
) where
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

    anchor.apply_to_window(&win, layer, 0, margin);
    gtk_layer_shell::set_keyboard_interactivity(&win, true);

    build_ui(&win, app);
    attach_revealer_and_close_handlers(&win, reveal_ms, true);
}

fn toggle_deadless_popup<S, FPop>(
    app: &Application,
    layer: Layer,
    anchor: Anchor,
    reveal_ms: u32,
    popup_slot: &Rc<RefCell<Option<ApplicationWindow>>>,
    state: S,
    build_popup_ui: &FPop,
) where
    FPop: Fn(&ApplicationWindow, &Application, S) -> anyhow::Result<()>,
{
    if let Some(win) = popup_slot.borrow().clone() {
        win.close();
        return;
    }

    let win = ApplicationWindow::builder()
        .application(app)
        .decorated(false)
        .build();

    win.set_app_paintable(true);
    if let Some(visual) = gdk::Screen::default().and_then(|s| s.rgba_visual()) {
        win.set_visual(Some(&visual));
    }

    anchor.apply_to_window(&win, layer, 0, 10);
    gtk_layer_shell::set_keyboard_interactivity(&win, true);

    if let Err(e) = build_popup_ui(&win, app, state) {
        eprintln!("failed to create popup ui: {e:#}");
        unsafe {
            win.destroy();
        }
        return;
    }

    let slot_on_destroy = Rc::clone(popup_slot);
    win.connect_destroy(move |_| {
        *slot_on_destroy.borrow_mut() = None;
    });

    *popup_slot.borrow_mut() = Some(win.clone());
    attach_revealer_and_close_handlers(&win, reveal_ms, false);
}
