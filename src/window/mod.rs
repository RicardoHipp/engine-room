//! Das Programmfenster: Ereignisschleife, Zeichnen und Platz auf dem
//! Bildschirm.

mod webviews;

use std::num::NonZeroU32;
use std::path::PathBuf;
use std::rc::Rc;
use std::sync::mpsc::{Receiver, channel};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use egui_software_backend::{BufferMutRef, ColorFieldOrder, EguiSoftwareRender};
use winit::application::ApplicationHandler;
use winit::dpi::{PhysicalPosition, PhysicalSize};
use winit::event::{ElementState, StartCause, TouchPhase, WindowEvent};
use winit::event_loop::{ActiveEventLoop, ControlFlow, EventLoop, OwnedDisplayHandle};
use winit::window::{Icon, Theme, Window, WindowId};

use crate::app::backend::{Backend, Emitter, Event};
use crate::app::{Dashboard, WindowRequest};
use crate::model::settings::SettingsStore;
use crate::platform::window::{
    Monitor, TrayHandle, TrayMenu, mark_fullscreen, monitors, raise_above_desktop, start_tray, unminimize,
};
use crate::services::claude;
use crate::ui::{LOGO, Screen};
use webviews::WebViews;

const MIN_SIZE: PhysicalSize<u32> = PhysicalSize::new(720, 520);
const MAX_START_SIZE: PhysicalSize<u32> = PhysicalSize::new(1920, 1080);
/// Windows ordnet Fenster nach dem Anstecken eines Bildschirms noch um.
const DISPLAY_SETTLE_TIME: Duration = Duration::from_millis(1500);
/// "Desktop anzeigen" legt den Desktop erst kurz nach dem Minimieren über alles;
/// so lange und so oft wird danach geschaut.
const DESKTOP_WATCH_TIME: Duration = Duration::from_secs(1);
const DESKTOP_WATCH_INTERVAL: Duration = Duration::from_millis(15);
const TRAY_ICON: &[u8] = include_bytes!("../../assets/tray.png");

pub struct Options {
    pub data_directory: PathBuf,
    /// Unterscheidet Instanzen mit verschiedenen Datenordnern.
    pub instance_key: String,
    /// Fester Bildschirm wird ignoriert (zum Ausprobieren).
    pub windowed: bool,
    pub autostart: bool,
}

/// Weckt die Ereignisschleife; die Daten liegen im Kanal.
struct Wake;

pub fn run(options: Options) -> Result<(), String> {
    let event_loop = EventLoop::<Wake>::with_user_event().build().map_err(|error| error.to_string())?;
    let proxy = event_loop.create_proxy();
    let (sender, events) = channel();
    let emitter = Emitter::new(
        sender,
        Arc::new(move || {
            let _ = proxy.send_event(Wake);
        }),
    );
    let preferences = SettingsStore::new(&options.data_directory).load();
    let backend = Backend::start(emitter.clone(), preferences.refresh_seconds());
    let mut dashboard = Dashboard::new(&options.data_directory, backend);
    dashboard.offer_claude_card(claude::program().is_some());
    let tray_menu = Arc::new(Mutex::new(TrayMenu::default()));
    let tray = start_tray(&options.instance_key, TRAY_ICON, tray_menu.clone(), {
        let emitter = emitter.clone();
        move |event| emitter.emit(Event::Tray(event))
    });
    let mut host = Host {
        web_views: WebViews::new(&options.data_directory, emitter),
        options,
        dashboard,
        events,
        tray_menu,
        _tray: tray,
        screen: Screen::default(),
        window: None,
        display: event_loop.owned_display_handle(),
        redraw_at: None,
        check_displays_at: None,
    };
    event_loop.run_app(&mut host).map_err(|error| error.to_string())?;
    host.dashboard.save_now();
    Ok(())
}

/// Alles, was am sichtbaren Fenster hängt.
struct Canvas {
    window: Rc<Window>,
    surface: softbuffer::Surface<OwnedDisplayHandle, Rc<Window>>,
    input: egui_winit::State,
    context: egui::Context,
    renderer: EguiSoftwareRender,
    visible: bool,
    /// Eine Maustaste ist gedrückt.
    pressed: bool,
    /// Meldung, dass der Zeiger das Fenster bei gedrückter Taste verlassen hat.
    /// Sie wartet bis zum Loslassen, sonst ginge der Klick verloren.
    pending_leave: Option<WindowEvent>,
    /// Farbe der Titelleiste, wie zuletzt gesetzt.
    title_bar: Option<Theme>,
    /// Bildschirm, den das Fenster gerade ganz füllt.
    covering: Option<Monitor>,
    /// Über den eigenen Knopf minimiert; dann bleibt das Fenster unten.
    minimized_on_purpose: bool,
    /// Bis dahin legt sich das Fenster wieder über den Desktop.
    watch_desktop_until: Option<Instant>,
}

struct Host {
    options: Options,
    dashboard: Dashboard,
    events: Receiver<Event>,
    tray_menu: Arc<Mutex<TrayMenu>>,
    _tray: TrayHandle,
    screen: Screen,
    web_views: WebViews,
    window: Option<Canvas>,
    display: OwnedDisplayHandle,
    redraw_at: Option<Instant>,
    check_displays_at: Option<Instant>,
}

impl Canvas {
    fn create(event_loop: &ActiveEventLoop, display: OwnedDisplayHandle) -> Result<Self, String> {
        let attributes = Window::default_attributes()
            .with_title("Engine Room")
            .with_window_icon(window_icon())
            .with_min_inner_size(MIN_SIZE)
            .with_visible(false)
            // Beim Autostart nicht den Fokus stehlen.
            .with_active(false);
        let window = Rc::new(event_loop.create_window(attributes).map_err(|error| error.to_string())?);
        let context = softbuffer::Context::new(display).map_err(|error| error.to_string())?;
        let surface = softbuffer::Surface::new(&context, window.clone()).map_err(|error| error.to_string())?;
        let context = egui::Context::default();
        let scale = window.scale_factor() as f32;
        let input = egui_winit::State::new(context.clone(), egui::ViewportId::ROOT, &window, Some(scale), None, None);
        let renderer = EguiSoftwareRender::new(ColorFieldOrder::Bgra).with_caching(true);
        Ok(Self {
            window,
            surface,
            input,
            context,
            renderer,
            visible: false,
            pressed: false,
            pending_leave: None,
            title_bar: None,
            covering: None,
            minimized_on_purpose: false,
            watch_desktop_until: None,
        })
    }

    fn show(&mut self) {
        self.visible = true;
        self.window.set_minimized(false);
        self.window.set_visible(true);
        self.window.request_redraw();
    }

    fn minimize(&mut self) {
        self.minimized_on_purpose = true;
        self.window.set_minimized(true);
    }

    /// Im Vollbild kommt das Fenster sofort zurück, wenn Windows es
    /// minimiert hat, etwa über "Desktop anzeigen".
    fn on_resized(&mut self) {
        if self.window.is_minimized() != Some(true) {
            self.minimized_on_purpose = false;
        } else if self.covering.is_some() && self.visible && !self.minimized_on_purpose {
            unminimize(&*self.window);
            self.window.request_redraw();
            self.watch_desktop_until = Some(Instant::now() + DESKTOP_WATCH_TIME);
        }
    }

    fn watch_desktop(&mut self) {
        let Some(until) = self.watch_desktop_until else {
            return;
        };
        let is_covering = self.covering.is_some() && self.visible;
        if Instant::now() > until || !is_covering {
            self.watch_desktop_until = None;
        } else {
            raise_above_desktop(&*self.window);
        }
    }

    fn hide(&mut self) {
        self.visible = false;
        self.window.set_visible(false);
    }

    /// Randlos über den ganzen Bildschirm.
    fn cover(&mut self, monitor: &Monitor) {
        self.window.set_decorations(false);
        self.window.set_outer_position(PhysicalPosition::new(monitor.x, monitor.y));
        let _ = self.window.request_inner_size(PhysicalSize::new(monitor.width, monitor.height));
        mark_fullscreen(&*self.window, true);
        self.covering = Some(monitor.clone());
    }

    /// Normales Fenster in der Mitte von `monitor`.
    fn restore(&mut self, monitor: &Monitor) {
        mark_fullscreen(&*self.window, false);
        self.window.set_decorations(true);
        let width = (monitor.width * 9 / 10).min(MAX_START_SIZE.width);
        let height = (monitor.height * 9 / 10).min(MAX_START_SIZE.height) - 32;
        let x = monitor.x + (monitor.width - width) as i32 / 2;
        let y = monitor.y + (monitor.height - height - 32) as i32 / 2;
        self.window.set_outer_position(PhysicalPosition::new(x, y));
        let _ = self.window.request_inner_size(PhysicalSize::new(width, height));
        self.covering = None;
    }

    /// Bildschirm unter der Fenstermitte.
    fn current_monitor(&self) -> Option<Monitor> {
        let position = self.window.outer_position().ok()?;
        let size = self.window.outer_size();
        let (x, y) = (position.x + size.width as i32 / 2, position.y + size.height as i32 / 2);
        let list = monitors();
        let contains =
            |m: &&Monitor| (m.x..m.x + m.width as i32).contains(&x) && (m.y..m.y + m.height as i32).contains(&y);
        list.iter().find(contains).or(list.first()).cloned()
    }
}

fn window_icon() -> Option<Icon> {
    let image = crate::app::backend::decode_image(LOGO, 64)?;
    Icon::from_rgba(image.rgba, image.width as u32, image.height as u32).ok()
}

impl Host {
    /// Legt das Fenster dorthin, wo es laut Einstellungen hingehört.
    fn apply_target_display(&mut self) {
        let Some(canvas) = &mut self.window else {
            return;
        };
        let list = monitors();
        let target = self.dashboard.preferences.target_display.as_ref().filter(|_| !self.options.windowed);
        match target {
            Some(target) => match list.iter().find(|monitor| monitor.matches(target)) {
                Some(monitor) => {
                    canvas.cover(monitor);
                    canvas.show();
                }
                None => canvas.hide(),
            },
            None => {
                // Bevorzugt den Bildschirm neben dem Hauptbildschirm.
                let secondary = list.iter().find(|monitor| (monitor.x, monitor.y) != (0, 0));
                if let Some(monitor) = secondary.or(list.first())
                    && (canvas.covering.is_some() || !canvas.visible)
                {
                    canvas.restore(monitor);
                }
                canvas.show();
            }
        }
        self.dashboard.view.fullscreen = canvas.covering.is_some();
    }

    fn on_displays_changed(&mut self) {
        let target = self.dashboard.preferences.target_display.as_ref().filter(|_| !self.options.windowed);
        let Some(canvas) = &mut self.window else {
            return;
        };
        match target {
            Some(target) if !monitors().iter().any(|monitor| monitor.matches(target)) => {
                canvas.hide();
                self.check_displays_at = None;
            }
            Some(_) => self.check_displays_at = Some(Instant::now() + DISPLAY_SETTLE_TIME),
            None => {}
        }
    }

    fn toggle_fullscreen(&mut self) {
        let Some(canvas) = &mut self.window else {
            return;
        };
        if let Some(monitor) = canvas.current_monitor() {
            if canvas.covering.is_some() {
                canvas.restore(&monitor)
            } else {
                // Ein fest gewählter Bildschirm gilt auch, wenn das Fenster gerade woanders liegt.
                let target = self.dashboard.preferences.target_display.as_ref().filter(|_| !self.options.windowed);
                let chosen = target.and_then(|target| monitors().into_iter().find(|monitor| monitor.matches(target)));
                canvas.cover(&chosen.unwrap_or(monitor))
            }
            canvas.window.request_redraw();
        }
        self.dashboard.view.fullscreen = canvas.covering.is_some();
    }

    fn handle_requests(&mut self, event_loop: &ActiveEventLoop) {
        for request in std::mem::take(&mut self.dashboard.window_requests) {
            match request {
                WindowRequest::ApplyTargetDisplay => self.apply_target_display(),
                WindowRequest::DisplaysChanged => self.on_displays_changed(),
                WindowRequest::WatchDesktop => {
                    if let Some(canvas) = self.window.as_mut().filter(|canvas| canvas.covering.is_some()) {
                        canvas.watch_desktop_until = Some(Instant::now() + DESKTOP_WATCH_TIME);
                    }
                }
                WindowRequest::ToggleFullscreen => self.toggle_fullscreen(),
                WindowRequest::Quit => event_loop.exit(),
                WindowRequest::Minimize => {
                    if let Some(canvas) = &mut self.window {
                        canvas.minimize();
                    }
                }
                WindowRequest::Hide => {
                    if let Some(canvas) = &mut self.window {
                        canvas.hide();
                    }
                }
                WindowRequest::Show => {
                    if let Some(canvas) = &mut self.window {
                        canvas.show();
                        canvas.window.focus_window();
                    }
                }
            }
        }
    }

    fn update_tray_menu(&self) {
        let text = self.dashboard.text;
        if let Ok(mut menu) = self.tray_menu.lock() {
            *menu = TrayMenu {
                show_label: text.t("Fenster anzeigen").into(),
                display_label: text.t("Immer im Vollbild auf").into(),
                none_label: text.t("Kein fester Bildschirm").into(),
                quit_label: text.t("Beenden").into(),
                chosen: self.dashboard.preferences.target_display.clone(),
            };
        }
    }

    fn draw(&mut self) {
        let Some(canvas) = &mut self.window else {
            return;
        };
        let size = canvas.window.inner_size();
        let (Some(width), Some(height)) = (NonZeroU32::new(size.width), NonZeroU32::new(size.height)) else {
            return;
        };
        if !canvas.visible || canvas.window.is_minimized() == Some(true) {
            return;
        }
        let title_bar = if self.dashboard.preferences.is_light() { Theme::Light } else { Theme::Dark };
        if canvas.title_bar != Some(title_bar) {
            canvas.title_bar = Some(title_bar);
            canvas.window.set_theme(Some(title_bar));
        }
        let raw_input = canvas.input.take_egui_input(&canvas.window);
        let output = canvas.context.run_ui(raw_input, |ui| self.screen.show(&mut self.dashboard, ui));
        canvas.input.handle_platform_output(&canvas.window, output.platform_output);
        let scale = output.pixels_per_point;
        let primitives = canvas.context.tessellate(output.shapes, scale);
        if canvas.surface.resize(width, height).is_err() {
            return;
        }
        let Ok(mut buffer) = canvas.surface.buffer_mut() else {
            return;
        };
        buffer.fill(0);
        let mut target =
            BufferMutRef::new(bytemuck::cast_slice_mut(&mut buffer), size.width as usize, size.height as usize);
        canvas.renderer.render(&mut target, &primitives, &output.textures_delta, scale);
        let _ = buffer.present();
        self.redraw_at = output
            .viewport_output
            .get(&egui::ViewportId::ROOT)
            .and_then(|viewport| Instant::now().checked_add(viewport.repaint_delay));
        self.web_views.update(&canvas.window, &mut self.dashboard.browser, self.screen.web_area, scale);
    }

    fn request_redraw(&self) {
        if let Some(canvas) = self.window.as_ref().filter(|canvas| canvas.visible) {
            canvas.window.request_redraw();
        }
    }
}

impl ApplicationHandler<Wake> for Host {
    fn resumed(&mut self, event_loop: &ActiveEventLoop) {
        if self.window.is_some() {
            return;
        }
        match Canvas::create(event_loop, self.display.clone()) {
            Ok(canvas) => self.window = Some(canvas),
            Err(error) => {
                eprintln!("Fenster konnte nicht erstellt werden: {error}");
                event_loop.exit();
                return;
            }
        }
        self.update_tray_menu();
        self.apply_target_display();
        if !self.options.autostart
            && let Some(canvas) = self.window.as_ref().filter(|canvas| canvas.visible)
        {
            canvas.window.focus_window();
        }
    }

    fn new_events(&mut self, _: &ActiveEventLoop, cause: StartCause) {
        if !matches!(cause, StartCause::ResumeTimeReached { .. }) {
            return;
        }
        let now = Instant::now();
        if let Some(canvas) = &mut self.window {
            canvas.watch_desktop();
        }
        if self.check_displays_at.is_some_and(|at| at <= now) {
            self.check_displays_at = None;
            self.apply_target_display();
        }
        if self.redraw_at.is_some_and(|at| at <= now) {
            self.redraw_at = None;
            self.request_redraw();
        }
    }

    fn user_event(&mut self, event_loop: &ActiveEventLoop, _: Wake) {
        let mut changed = false;
        while let Ok(event) = self.events.try_recv() {
            self.dashboard.handle(event);
            changed = true;
        }
        self.handle_requests(event_loop);
        if changed {
            self.request_redraw();
        }
    }

    fn window_event(&mut self, event_loop: &ActiveEventLoop, _: WindowId, event: WindowEvent) {
        let Some(canvas) = &mut self.window else {
            return;
        };
        match &event {
            WindowEvent::RedrawRequested => {
                self.draw();
                self.handle_requests(event_loop);
                self.update_tray_menu();
                return;
            }
            // Schließen lässt das Programm im Infobereich weiterlaufen.
            WindowEvent::CloseRequested => {
                canvas.hide();
                return;
            }
            WindowEvent::Resized(_) => canvas.on_resized(),
            WindowEvent::CursorLeft { .. } if canvas.pressed => {
                canvas.pending_leave = Some(event);
                return;
            }
            WindowEvent::MouseInput { state, .. } => {
                canvas.pressed = *state == ElementState::Pressed;
                if canvas.pressed {
                    self.web_views.release_focus();
                }
            }
            WindowEvent::Touch(touch) if touch.phase == TouchPhase::Started => self.web_views.release_focus(),
            WindowEvent::CursorMoved { .. } => canvas.pending_leave = None,
            _ => {}
        }
        if let Some(leave) = canvas.pending_leave.take_if(|_| !canvas.pressed) {
            let _ = canvas.input.on_window_event(&canvas.window, &event);
            let _ = canvas.input.on_window_event(&canvas.window, &leave);
            canvas.window.request_redraw();
            return;
        }
        if canvas.input.on_window_event(&canvas.window, &event).repaint {
            canvas.window.request_redraw();
        }
    }

    fn about_to_wait(&mut self, event_loop: &ActiveEventLoop) {
        let watching = self.window.as_ref().is_some_and(|canvas| canvas.watch_desktop_until.is_some());
        let watch_at = watching.then(|| Instant::now() + DESKTOP_WATCH_INTERVAL);
        let next = [self.redraw_at, self.check_displays_at, watch_at].into_iter().flatten().min();
        event_loop.set_control_flow(next.map_or(ControlFlow::Wait, ControlFlow::WaitUntil));
    }
}
