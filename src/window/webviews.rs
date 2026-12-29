//! Eingebettete Webseiten für SideBrows (WebView2). Sie entstehen erst, wenn
//! SideBrows geöffnet wird.

use std::collections::HashMap;
use std::path::Path;

use winit::window::Window;
use wry::dpi::{PhysicalPosition, PhysicalSize};
use wry::{NewWindowResponse, PageLoadEvent, PermissionResponse, Rect, WebContext, WebView, WebViewBuilder};

use crate::app::backend::{BrowserEvent, Emitter, Event};
use crate::app::browser::{Browser, BrowserAction};

/// Meldet Strg+L aus der Webseite, damit die Adresszeile den Fokus bekommt.
const SHORTCUT_SCRIPT: &str = "window.addEventListener('keydown', event => {
    if (event.ctrlKey && !event.altKey && event.key.toLowerCase() === 'l') {
        event.preventDefault();
        window.ipc.postMessage('adresse');
    }
}, true);";

pub struct WebViews {
    context: WebContext,
    emitter: Emitter,
    views: HashMap<u64, WebView>,
    shown: Option<u64>,
    area: Option<egui::Rect>,
}

impl WebViews {
    pub fn new(data_directory: &Path, emitter: Emitter) -> Self {
        let context = WebContext::new(Some(data_directory.join("browser")));
        Self { context, emitter, views: HashMap::new(), shown: None, area: None }
    }

    /// Gleicht die Webseiten mit den Tabs ab und zeigt die aktive an.
    pub fn update(&mut self, window: &Window, browser: &mut Browser, area: Option<egui::Rect>, scale: f32) {
        self.views.retain(|id, _| browser.tabs.iter().any(|tab| tab.id == *id));
        let bounds = area.map(|area| physical(area, scale));
        if let Some(bounds) = bounds
            && let Some(tab) = browser.active_tab()
            && !self.views.contains_key(&tab.id)
        {
            match self.create(window, tab.id, &tab.address, bounds) {
                Ok(view) => drop(self.views.insert(tab.id, view)),
                Err(error) => {
                    eprintln!("WebView2: {error}");
                    browser.message = Some("SideBrows benötigt die WebView2-Laufzeit von Microsoft.");
                }
            }
        }
        for (id, action) in browser.actions.drain(..) {
            if let Some(view) = self.views.get(&id) {
                let _ = match action {
                    BrowserAction::Open(address) => view.load_url(&address),
                    BrowserAction::Back => view.evaluate_script("history.back()"),
                    BrowserAction::Forward => view.evaluate_script("history.forward()"),
                    BrowserAction::Reload => view.reload(),
                };
            }
        }
        let wanted = area.map(|_| browser.active);
        if wanted != self.shown || area != self.area {
            for (id, view) in &self.views {
                let visible = Some(*id) == wanted;
                if let Some(bounds) = bounds.filter(|_| visible) {
                    let _ = view.set_bounds(bounds);
                }
                let _ = view.set_visible(visible);
            }
            self.shown = wanted;
            self.area = area;
        }
    }

    /// Ein Klick neben die Webseite gibt die Tastatur ans Dashboard zurück.
    pub fn release_focus(&self) {
        if let Some(view) = self.shown.and_then(|id| self.views.get(&id)) {
            let _ = view.focus_parent();
        }
    }

    fn create(&mut self, window: &Window, tab: u64, address: &str, bounds: Rect) -> wry::Result<WebView> {
        let send = {
            let emitter = self.emitter.clone();
            move |event| emitter.emit(Event::Browser { tab, event })
        };
        let (title, load, popup, shortcut) = (send.clone(), send.clone(), send.clone(), send);
        WebViewBuilder::new_with_web_context(&mut self.context)
            .with_bounds(bounds)
            .with_url(address)
            .with_devtools(false)
            .with_initialization_script_for_main_only(SHORTCUT_SCRIPT, true)
            .with_ipc_handler(move |message| {
                if message.body() == "adresse" {
                    shortcut(BrowserEvent::FocusAddress);
                }
            })
            // Mikrofon, Kamera, Standort und Ähnliches bleiben gesperrt.
            .with_permission_handler(|_| PermissionResponse::Deny)
            .with_navigation_handler(|address| is_allowed(&address))
            .with_new_window_req_handler(move |address, _| {
                if is_allowed(&address) {
                    popup(BrowserEvent::OpenTab(address));
                }
                NewWindowResponse::Deny
            })
            .with_document_title_changed_handler(move |text| title(BrowserEvent::Title(text)))
            .with_on_page_load_handler(move |event, address| {
                load(BrowserEvent::Loading(matches!(event, PageLoadEvent::Started)));
                load(BrowserEvent::Address(address));
            })
            .with_focused(false)
            .build_as_child(window)
    }
}

fn is_allowed(address: &str) -> bool {
    address.starts_with("https://") || address == "about:blank"
}

fn physical(area: egui::Rect, scale: f32) -> Rect {
    let round = |value: f32| (value * scale).round();
    Rect {
        position: PhysicalPosition::new(round(area.left()) as i32, round(area.top()) as i32).into(),
        size: PhysicalSize::new(round(area.width()) as u32, round(area.height()) as u32).into(),
    }
}
