use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::time::Duration;

use crate::widget_manage::parcer::{DisplayConfig, Parser};
use crate::window_manage::css_loader::StyleWatcher;
use crate::window_manage::flags;
use gtk::prelude::*;
use gtk::{gdk, glib, Application, ApplicationWindow};
use gtk_layer_shell::Layer;

const REVEAL_DURATION_MS: u32 = 250;
const PANEL_EXCLUSIVE_ZONE: i32 = 35;
const DEFAULT_FLOATABLE: bool = false;
const DEFAULT_LIFETIME_MS: i32 = 10000;
const FLOAT_TRIGGER_SIZE_PX: i32 = 2;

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
                gtk_layer_shell::set_exclusive_zone(win, exclusive_zone);
            }
            Anchor::Bottom => {
                gtk_layer_shell::set_anchor(win, Edge::Bottom, true);
                gtk_layer_shell::set_margin(win, Edge::Bottom, margin);
                gtk_layer_shell::set_exclusive_zone(win, exclusive_zone);
            }
            Anchor::Left => {
                gtk_layer_shell::set_anchor(win, Edge::Left, true);
                gtk_layer_shell::set_margin(win, Edge::Left, margin);
                gtk_layer_shell::set_exclusive_zone(win, exclusive_zone);
            }
            Anchor::Right => {
                gtk_layer_shell::set_anchor(win, Edge::Right, true);
                gtk_layer_shell::set_margin(win, Edge::Right, margin);
                gtk_layer_shell::set_exclusive_zone(win, exclusive_zone);
            }
            Anchor::TopLet => {
                gtk_layer_shell::set_anchor(win, Edge::Top, true);
                gtk_layer_shell::set_anchor(win, Edge::Left, true);
                gtk_layer_shell::set_margin(win, Edge::Top, margin);
                gtk_layer_shell::set_margin(win, Edge::Left, margin);
                gtk_layer_shell::set_exclusive_zone(win, exclusive_zone);
            }
            Anchor::TopRight => {
                gtk_layer_shell::set_anchor(win, Edge::Top, true);
                gtk_layer_shell::set_anchor(win, Edge::Right, true);
                gtk_layer_shell::set_margin(win, Edge::Top, margin);
                gtk_layer_shell::set_margin(win, Edge::Right, margin);
                gtk_layer_shell::set_exclusive_zone(win, exclusive_zone);
            }
            Anchor::BottomLeft => {
                gtk_layer_shell::set_anchor(win, Edge::Bottom, true);
                gtk_layer_shell::set_anchor(win, Edge::Left, true);
                gtk_layer_shell::set_margin(win, Edge::Bottom, margin);
                gtk_layer_shell::set_margin(win, Edge::Left, margin);
                gtk_layer_shell::set_exclusive_zone(win, exclusive_zone);
            }
            Anchor::BottomRight => {
                gtk_layer_shell::set_anchor(win, Edge::Bottom, true);
                gtk_layer_shell::set_anchor(win, Edge::Right, true);
                gtk_layer_shell::set_margin(win, Edge::Bottom, margin);
                gtk_layer_shell::set_margin(win, Edge::Right, margin);
                gtk_layer_shell::set_exclusive_zone(win, exclusive_zone);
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

/// Загружает список дисплеев из конфигурации.
fn load_display_configs() -> Vec<DisplayConfig> {
    Parser::new().parse().map(|c| c.displays).unwrap_or_default()
}

/// Строит стандартную конфигурацию `DisplayConfig` по параметрам `gdk::Monitor`.
fn default_display_config(monitor: &gdk::Monitor, primary: bool) -> DisplayConfig {
    let geom = monitor.geometry();
    let name = monitor
        .model()
        .or_else(|| monitor.manufacturer())
        .map(|s| s.to_string())
        .unwrap_or_default();

    DisplayConfig {
        name,
        primary,
        mode: format!("{}x{}", geom.width(), geom.height()),
        scale: f64::from(monitor.scale_factor().max(1)),
        transform: "normal".to_string(),
        position: [geom.x(), geom.y()],
    }
}

/// Подбирает `DisplayConfig` для монитора: из конфига, либо стандартный.
/// Возвращает `(config, is_unidentified)`.
fn resolve_monitor_config(
    monitor: &gdk::Monitor,
    is_first: bool,
    cfg_displays: &[DisplayConfig],
) -> (DisplayConfig, bool) {
    if cfg_displays.is_empty() {
        return (default_display_config(monitor, is_first), false);
    }

    match find_display_for_monitor(monitor, cfg_displays) {
        Some(cfg) => (cfg.clone(), false),
        None => (default_display_config(monitor, false), true),
    }
}

/// Собирает список подключённых мониторов с их конфигурациями.
fn collect_monitor_configs(display: &gdk::Display) -> Vec<(gdk::Monitor, DisplayConfig)> {
    let cfg_displays = load_display_configs();
    let n_monitors = display.n_monitors();
    let mut has_unidentified =
        !cfg_displays.is_empty() && (n_monitors.max(0) as usize) > cfg_displays.len();
    let mut resolved = Vec::with_capacity(n_monitors.max(0) as usize);

    for i in 0..n_monitors {
        if let Some(monitor) = display.monitor(i) {
            let (cfg, unidentified) = resolve_monitor_config(&monitor, i == 0, &cfg_displays);
            if unidentified {
                has_unidentified = true;
            }
            resolved.push((monitor, cfg));
        }
    }

    if has_unidentified {
        eprintln!("Warning: unidentified monitors");
    }

    resolved
}

/// Подбирает конфигурацию для нового монитора из события `monitor-added`.
fn resolve_added_monitor(display: &gdk::Display, monitor: &gdk::Monitor) -> DisplayConfig {
    let cfg_displays = load_display_configs();
    let is_first = display.monitor(0).as_ref() == Some(monitor);
    let (cfg, unidentified) = resolve_monitor_config(monitor, is_first, &cfg_displays);
    let extra_monitors =
        !cfg_displays.is_empty() && (display.n_monitors().max(0) as usize) > cfg_displays.len();

    if unidentified || extra_monitors {
        eprintln!("Warning: unidentified monitors");
    }

    cfg
}

/// Подбирает `Anchor` для монитора с учётом найденного `DisplayConfig` и статичного крепления приложения.
pub fn anchor_for_display(display_cfg: Option<&DisplayConfig>, app_anchor: Anchor) -> Anchor {
    match display_cfg {
        Some(_) => app_anchor,
        None => app_anchor,
    }
}

/// Настройки поведения панели в плавающем режиме.
#[derive(Debug, Clone, Copy)]
pub struct PanelFloatConfig {
    /// Создавать панель в плавающем режиме (выезжает при наведении на край экрана).
    pub floatable: bool,
    /// Время (в миллисекундах), которое панель остаётся открытой после ухода курсора.
    pub float_delay: i32,
}

impl Default for PanelFloatConfig {
    fn default() -> Self {
        Self {
            floatable: DEFAULT_FLOATABLE,
            float_delay: DEFAULT_LIFETIME_MS,
        }
    }
}

/// Обёртка над `gtk::Application` с единым lifecycle, `StyleWatcher`, `AppType`, слоем `Layer` и креплением `Anchor`.
pub struct BarricadeApp {
    pub app: Application,
    pub kind: AppType,
    pub layer: Layer,
    pub anchor: Anchor,
    pub margin: i32,
    pub floatable: Option<bool>,
    pub lifetime: Option<i32>,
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
                let _ = app.hold();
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
            margin,
            floatable: None,
            lifetime: None,
        }
    }

    /// Включает или отключает плавающий режим панели (`None` -> `false`).
    pub fn set_floatable(mut self, floatable: Option<bool>) -> Self {
        self.floatable = floatable;
        self
    }

    /// Задаёт время жизни (мс) для плавающей панели (задержка до скрытия) и всплывающего окна `DeadlessPopup` (`None` -> 10 секунд, `Some(0)` для `DeadlessPopup` -> без автозакрытия).
    pub fn set_lifetime(mut self, lifetime: Option<i32>) -> Self {
        self.lifetime = lifetime;
        self
    }

    /// Режим панели (`AppType::Panel`): создаёт окна на подходящих мониторах и следит за hotplug.
    pub fn run_panel<F>(self, build_ui: F) -> anyhow::Result<()>
    where
        F: Fn(&ApplicationWindow, &Application, Option<&DisplayConfig>) + Clone + 'static,
    {
        let update_flag = flags::panel::parse_env();
        let layer = self.layer;
        let anchor = self.anchor;
        let margin = self.margin;
        let float_cfg = PanelFloatConfig {
            floatable: self.floatable.unwrap_or(DEFAULT_FLOATABLE),
            float_delay: self.lifetime.unwrap_or(DEFAULT_LIFETIME_MS),
        };
        let monitor_hooked = Rc::new(Cell::new(false));
        let build_ui_act = build_ui.clone();
        let hook_act = Rc::clone(&monitor_hooked);

        self.app.connect_activate(move |app| {
            rebuild_panel_windows(app, layer, anchor, margin, float_cfg, &build_ui_act);

            if !hook_act.get() {
                hook_act.set(true);
                if let Some(display) = gdk::Display::default() {
                    let app_clone = app.clone();
                    let build_ui_mon = build_ui_act.clone();
                    display.connect_monitor_added(move |display, monitor| {
                        let resolved_cfg = resolve_added_monitor(display, monitor);
                        let resolved_anchor = anchor_for_display(Some(&resolved_cfg), anchor);
                        create_panel_window(
                            &app_clone,
                            monitor,
                            Some(&resolved_cfg),
                            layer,
                            resolved_anchor,
                            &build_ui_mon,
                            margin,
                            float_cfg,
                        );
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

        let bin_name = std::env::args().next().unwrap_or_default();
        self.app.run_with_args(&[bin_name]);
        Ok(())
    }

    /// Обычный toggle-попап (`AppType::Popup`): открывает/закрывает окно с `Revealer` по команде.
    pub fn run_popup<F>(self, build_ui: F) -> anyhow::Result<()>
    where
        F: Fn(&ApplicationWindow, &Application) + Clone + 'static,
    {
        let layer = self.layer;
        let anchor = self.anchor;
        let margin = self.margin;

        self.app.connect_command_line(move |app, cmd| {
            let switch = match flags::popup::parse(cmd.arguments()) {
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
                create_popup_window(app, layer, anchor, REVEAL_DURATION_MS, &build_ui, margin);
            }
            0
        });

        self.app.run();
        Ok(())
    }

    /// Бессмертный попап-демон (`AppType::DeadlessPopup`):
    /// - запускает `backend` (фоновый сервер/воркер и возвращает общее состояние `S`);
    /// - поднимает постоянные окна (`build_monitor_ui`) на мониторах и при `monitor_added`;
    /// - по флагам в `command_line` пересобирает окна мониторов (`update`) и переключает всплывающее окно (`switch`).
    pub fn run_deadless_popup<S, B, FMon, FPop>(
        self,
        backend: B,
        build_monitor_ui: FMon,
        build_popup_ui: FPop,
    ) -> anyhow::Result<()>
    where
        S: Clone + 'static,
        B: FnOnce(&Application) -> anyhow::Result<S> + 'static,
        FMon: Fn(&ApplicationWindow, &Application, &gdk::Monitor, Option<&DisplayConfig>, S)
            + Clone
            + 'static,
        FPop: Fn(&ApplicationWindow, &Application, S) -> anyhow::Result<()> + Clone + 'static,
    {
        let layer = self.layer;
        let anchor = self.anchor;
        let popup_lifetime_ms = self.lifetime.unwrap_or(DEFAULT_LIFETIME_MS);
        let state_slot: Rc<RefCell<Option<S>>> = Rc::new(RefCell::new(None));
        let monitors_initialized = Rc::new(Cell::new(false));
        let monitor_windows: Rc<RefCell<Vec<ApplicationWindow>>> = Rc::new(RefCell::new(Vec::new()));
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
        let monitor_windows_cmd = Rc::clone(&monitor_windows);
        let popup_cmd = Rc::clone(&popup_slot);
        let margin = self.margin;

        self.app.connect_command_line(move |app, cmd| {
            let Some(state) = state_cmd.borrow().clone() else {
                eprintln!("backend state is not initialized");
                return 1;
            };

            let args = match flags::deadless_popup::parse(cmd.arguments()) {
                Ok(a) => a,
                Err(e) => {
                    eprintln!("{e}");
                    return 1;
                }
            };

            let first_init = !init_cmd.get();
            if first_init {
                init_cmd.set(true);
                init_deadless_monitor_windows(
                    app,
                    layer,
                    anchor,
                    state.clone(),
                    &build_monitor_ui,
                    margin,
                    &monitor_windows_cmd,
                );
            } else if args.update {
                rebuild_deadless_monitor_windows(
                    app,
                    layer,
                    anchor,
                    state.clone(),
                    &build_monitor_ui,
                    margin,
                    &monitor_windows_cmd,
                );
            }

            if args.switch {
                toggle_deadless_popup(
                    app,
                    layer,
                    anchor,
                    REVEAL_DURATION_MS,
                    popup_lifetime_ms,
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

fn revealer_transition_for_anchor(anchor: Anchor) -> gtk::RevealerTransitionType {
    match anchor {
        Anchor::Top | Anchor::TopFulscreen | Anchor::TopLet | Anchor::TopRight => {
            gtk::RevealerTransitionType::SlideDown
        }
        Anchor::Bottom | Anchor::BottomFulscreen | Anchor::BottomLeft | Anchor::BottomRight => {
            gtk::RevealerTransitionType::SlideUp
        }
        Anchor::Left | Anchor::LeftFulscreen => gtk::RevealerTransitionType::SlideRight,
        Anchor::Right | Anchor::RightFulscreen => gtk::RevealerTransitionType::SlideLeft,
        Anchor::Fulscreen => gtk::RevealerTransitionType::Crossfade,
    }
}

fn attach_floatable_panel(
    win: &ApplicationWindow,
    anchor: Anchor,
    float_delay_ms: i32,
    reveal_ms: u32,
) {
    let revealer = gtk::Revealer::new();
    revealer.set_transition_type(revealer_transition_for_anchor(anchor));
    revealer.set_transition_duration(reveal_ms);
    revealer.set_reveal_child(false);

    if let Some(child) = win.child() {
        win.remove(&child);
        revealer.add(&child);
    }

    let is_vertical_axis = matches!(
        anchor,
        Anchor::Top
            | Anchor::TopFulscreen
            | Anchor::TopLet
            | Anchor::TopRight
            | Anchor::Bottom
            | Anchor::BottomFulscreen
            | Anchor::BottomLeft
            | Anchor::BottomRight
            | Anchor::Fulscreen
    );
    let trigger_at_start = matches!(
        anchor,
        Anchor::Top
            | Anchor::TopFulscreen
            | Anchor::TopLet
            | Anchor::TopRight
            | Anchor::Left
            | Anchor::LeftFulscreen
            | Anchor::Fulscreen
    );

    let orientation = if is_vertical_axis {
        gtk::Orientation::Vertical
    } else {
        gtk::Orientation::Horizontal
    };
    let container = gtk::Box::new(orientation, 0);

    let trigger = gtk::Box::new(orientation, 0);
    if is_vertical_axis {
        trigger.set_size_request(-1, FLOAT_TRIGGER_SIZE_PX);
        trigger.set_hexpand(true);
    } else {
        trigger.set_size_request(FLOAT_TRIGGER_SIZE_PX, -1);
        trigger.set_vexpand(true);
    }

    if trigger_at_start {
        container.pack_start(&trigger, false, false, 0);
        container.pack_start(&revealer, true, true, 0);
    } else {
        container.pack_start(&revealer, true, true, 0);
        container.pack_end(&trigger, false, false, 0);
    }

    let event_box = gtk::EventBox::new();
    event_box.add_events(gdk::EventMask::ENTER_NOTIFY_MASK | gdk::EventMask::LEAVE_NOTIFY_MASK);
    event_box.add(&container);
    win.add(&event_box);

    let hide_timer: Rc<RefCell<Option<glib::SourceId>>> = Rc::new(RefCell::new(None));

    event_box.connect_enter_notify_event({
        let win = win.clone();
        let revealer = revealer.clone();
        let hide_timer = Rc::clone(&hide_timer);
        move |_, _| {
            if let Some(id) = hide_timer.borrow_mut().take() {
                id.remove();
            }
            gtk_layer_shell::set_exclusive_zone(&win, PANEL_EXCLUSIVE_ZONE);
            revealer.set_reveal_child(true);
            glib::Propagation::Proceed
        }
    });

    event_box.connect_leave_notify_event({
        let revealer = revealer.clone();
        let hide_timer = Rc::clone(&hide_timer);
        move |_, event| {
            if event.detail() == gdk::NotifyType::Inferior {
                return glib::Propagation::Proceed;
            }
            if let Some(id) = hide_timer.borrow_mut().take() {
                id.remove();
            }

            let revealer_hide = revealer.clone();
            let timer_clear = Rc::clone(&hide_timer);
            let id = glib::timeout_add_local_once(Duration::from_millis(float_delay_ms as u64), move || {
                *timer_clear.borrow_mut() = None;
                revealer_hide.set_reveal_child(false);
            });
            *hide_timer.borrow_mut() = Some(id);
            glib::Propagation::Proceed
        }
    });

    revealer.connect_child_revealed_notify({
        let win = win.clone();
        move |revealer| {
            if !revealer.is_child_revealed() {
                gtk_layer_shell::set_exclusive_zone(&win, 0);
            }
        }
    });

    win.connect_destroy(move |_| {
        if let Some(id) = hide_timer.borrow_mut().take() {
            id.remove();
        }
    });
}

fn create_panel_window<F>(
    app: &Application,
    monitor: &gdk::Monitor,
    display_cfg: Option<&DisplayConfig>,
    layer: Layer,
    anchor: Anchor,
    build_ui: &F,
    margin: i32,
    float_cfg: PanelFloatConfig,
) where
    F: Fn(&ApplicationWindow, &Application, Option<&DisplayConfig>),
{
    let win = ApplicationWindow::builder()
        .application(app)
        .decorated(false)
        .build();

    if float_cfg.floatable {
        win.set_app_paintable(true);
        if let Some(visual) = gdk::Screen::default().and_then(|s| s.rgba_visual()) {
            win.set_visual(Some(&visual));
        }
        anchor.apply_to_window(&win, layer, 0, margin);
    } else {
        anchor.apply_to_window(&win, layer, PANEL_EXCLUSIVE_ZONE, margin);
    }

    gtk_layer_shell::set_monitor(&win, monitor);
    build_ui(&win, app, display_cfg);

    if float_cfg.floatable {
        attach_floatable_panel(&win, anchor, float_cfg.float_delay, REVEAL_DURATION_MS);
    }

    win.show_all();
}

fn rebuild_panel_windows<F>(
    app: &Application,
    layer: Layer,
    app_anchor: Anchor,
    margin: i32,
    float_cfg: PanelFloatConfig,
    build_ui: &F,
) where
    F: Fn(&ApplicationWindow, &Application, Option<&DisplayConfig>),
{
    for win in app.windows() {
        win.close();
    }

    let Some(display) = gdk::Display::default() else {
        eprintln!("Could not get default display");
        return;
    };

    for (monitor, cfg) in collect_monitor_configs(&display) {
        let anchor = anchor_for_display(Some(&cfg), app_anchor);
        create_panel_window(
            app,
            &monitor,
            Some(&cfg),
            layer,
            anchor,
            build_ui,
            margin,
            float_cfg,
        );
    }
}

fn rebuild_deadless_monitor_windows<S, FMon>(
    app: &Application,
    layer: Layer,
    app_anchor: Anchor,
    state: S,
    build_monitor_ui: &FMon,
    margin: i32,
    monitor_windows: &Rc<RefCell<Vec<ApplicationWindow>>>,
) where
    S: Clone + 'static,
    FMon: Fn(&ApplicationWindow, &Application, &gdk::Monitor, Option<&DisplayConfig>, S),
{
    let existing: Vec<ApplicationWindow> = monitor_windows.borrow_mut().drain(..).collect();
    for win in existing {
        win.close();
    }

    let Some(display) = gdk::Display::default() else {
        eprintln!("Could not get default display");
        return;
    };

    for (monitor, cfg) in collect_monitor_configs(&display) {
        let anchor = anchor_for_display(Some(&cfg), app_anchor);
        create_deadless_monitor_window(
            app,
            &monitor,
            Some(&cfg),
            layer,
            anchor,
            state.clone(),
            build_monitor_ui,
            margin,
            monitor_windows,
        );
    }
}

fn init_deadless_monitor_windows<S, FMon>(
    app: &Application,
    layer: Layer,
    app_anchor: Anchor,
    state: S,
    build_monitor_ui: &FMon,
    margin: i32,
    monitor_windows: &Rc<RefCell<Vec<ApplicationWindow>>>,
) where
    S: Clone + 'static,
    FMon: Fn(&ApplicationWindow, &Application, &gdk::Monitor, Option<&DisplayConfig>, S)
        + Clone
        + 'static,
{
    rebuild_deadless_monitor_windows(
        app,
        layer,
        app_anchor,
        state.clone(),
        build_monitor_ui,
        margin,
        monitor_windows,
    );

    let Some(display) = gdk::Display::default() else {
        return;
    };

    let app_clone = app.clone();
    let build_mon_clone = build_monitor_ui.clone();
    let windows_clone = Rc::clone(monitor_windows);
    display.connect_monitor_added(move |display, monitor| {
        let resolved_cfg = resolve_added_monitor(display, monitor);
        let anchor = anchor_for_display(Some(&resolved_cfg), app_anchor);
        create_deadless_monitor_window(
            &app_clone,
            monitor,
            Some(&resolved_cfg),
            layer,
            anchor,
            state.clone(),
            &build_mon_clone,
            margin,
            &windows_clone,
        );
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
    margin: i32,
    monitor_windows: &Rc<RefCell<Vec<ApplicationWindow>>>,
) where
    FMon: Fn(&ApplicationWindow, &Application, &gdk::Monitor, Option<&DisplayConfig>, S),
{
    let win = ApplicationWindow::builder()
        .application(app)
        .decorated(false)
        .build();

    let windows_on_destroy = Rc::clone(monitor_windows);
    win.connect_destroy(move |destroyed| {
        windows_on_destroy
            .borrow_mut()
            .retain(|w| w != destroyed);
    });
    monitor_windows.borrow_mut().push(win.clone());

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
    popup_lifetime_ms: i32,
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

    let lifetime_timer: Rc<RefCell<Option<glib::SourceId>>> = Rc::new(RefCell::new(None));
    if popup_lifetime_ms > 0 {
        let win_for_timer = win.clone();
        let timer_clear = Rc::clone(&lifetime_timer);
        let id = glib::timeout_add_local_once(Duration::from_millis(popup_lifetime_ms as u64), move || {
            *timer_clear.borrow_mut() = None;
            win_for_timer.close();
        });
        *lifetime_timer.borrow_mut() = Some(id);
    }

    let slot_on_destroy = Rc::clone(popup_slot);
    let timer_on_destroy = Rc::clone(&lifetime_timer);
    win.connect_destroy(move |_| {
        if let Some(id) = timer_on_destroy.borrow_mut().take() {
            id.remove();
        }
        *slot_on_destroy.borrow_mut() = None;
    });

    *popup_slot.borrow_mut() = Some(win.clone());
    attach_revealer_and_close_handlers(&win, reveal_ms, false);
}
