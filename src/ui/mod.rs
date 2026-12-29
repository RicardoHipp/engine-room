//! Die Oberfläche. Jede Datei zeichnet einen Bereich und meldet Eingaben an
//! [`Dashboard`].

pub mod browser;
pub mod cards;
pub mod dialogs;
mod glide;
pub mod header;
#[cfg(test)]
mod screenshots;
pub mod sidebot;
pub mod theme;
pub mod widgets;

use std::collections::HashMap;
use std::time::Duration;

use egui::epaint::{Mesh, Vertex, WHITE_UV};
use egui::{
    Align, Color32, ColorImage, Key, Layout, Modifiers, Rect, Shape, TextureHandle, TextureOptions, Ui, pos2, vec2,
};

use crate::app::backend::{ImageSource, decode_image};
use crate::app::{Dashboard, Dialog, Section};
use crate::model::texts::Language;
use crate::platform::icons::Image;
use theme::{Theme, mix};
use widgets::inside;

/// Stellen, auf die das Tutorial zeigt.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Target {
    SectionButton,
    MenuButton,
    CpuCard,
    GameCard,
    NetworkCard,
    QuickAppsCard,
}

/// Was die Oberfläche über mehrere Bilder hinweg behält.
#[derive(Default)]
pub struct Screen {
    theme: Option<Theme>,
    images: HashMap<String, TextureHandle>,
    /// Hintergrundbild samt Länge der Quelle als Kennzeichen für Änderungen.
    background: Option<(usize, Option<TextureHandle>)>,
    targets: HashMap<Target, Rect>,
    /// Fläche für die eingebettete Webseite; `None`, wenn sie verborgen ist.
    pub web_area: Option<Rect>,
}

/// Alles, was ein Bereich zum Zeichnen braucht.
pub struct Scene<'a> {
    pub app: &'a mut Dashboard,
    pub theme: &'a Theme,
    pub text: Language,
    images: &'a mut HashMap<String, TextureHandle>,
    pub targets: &'a mut HashMap<Target, Rect>,
    pub web_area: &'a mut Option<Rect>,
}

impl Scene<'_> {
    /// Geladenes Bild oder `None`, bis es da ist.
    pub fn image(&mut self, key: &str, source: impl FnOnce() -> ImageSource) -> Option<TextureHandle> {
        if let Some(texture) = self.images.get(key) {
            return Some(texture.clone());
        }
        self.app.request_image(key, source);
        None
    }

    /// Mitgeliefertes Bild.
    pub fn asset(&mut self, ui: &Ui, key: &str, png: &[u8]) -> TextureHandle {
        self.images
            .entry(key.to_string())
            .or_insert_with(|| {
                let empty = Image { width: 1, height: 1, rgba: vec![0; 4] };
                upload(ui.ctx(), key, &decode_image(png, 512).unwrap_or(empty))
            })
            .clone()
    }
}

fn upload(context: &egui::Context, name: &str, image: &Image) -> TextureHandle {
    let pixels = ColorImage::from_rgba_unmultiplied([image.width, image.height], &image.rgba);
    context.load_texture(name, pixels, TextureOptions::LINEAR)
}

pub const LOGO: &[u8] = include_bytes!("../../assets/logo.png");
pub const DISCORD_LOGO: &[u8] = include_bytes!("../../assets/discord.png");

const OUTER_MARGIN: f32 = 28.0;
/// Spätestens dann erscheint das Dashboard auch ohne Messwerte.
const SPLASH_LIMIT: Duration = Duration::from_secs(4);

impl Screen {
    pub fn show(&mut self, app: &mut Dashboard, ui: &mut Ui) {
        app.tick();
        let theme = Theme::from_preferences(&app.preferences);
        if self.theme.as_ref() != Some(&theme) {
            theme.apply(ui.ctx());
            // Neue Schriften gelten erst ab dem nächsten Bild.
            let first = self.theme.is_none();
            self.theme = Some(theme.clone());
            ui.ctx().request_repaint();
            if first {
                return;
            }
        }
        for (key, image) in app.loaded_images.drain(..) {
            if let Some(image) = image {
                self.images.insert(key.clone(), upload(ui.ctx(), &key, &image));
            }
        }
        self.paint_background(app, ui, &theme);
        handle_keys(app, ui);

        self.web_area = None;
        if !app.data.measured && app.started.elapsed() < SPLASH_LIMIT {
            self.splash(app, ui, &theme);
            return;
        }
        let text = app.text;
        let mut scene = Scene {
            app,
            theme: &theme,
            text,
            images: &mut self.images,
            targets: &mut self.targets,
            web_area: &mut self.web_area,
        };
        let margin = if ui.max_rect().width() < 900.0 { 14.0 } else { OUTER_MARGIN };
        let area = ui.max_rect().shrink2(vec2(margin, 0.0));
        let header_height = header::height(area.width());
        let header_area = Rect::from_min_size(area.min + vec2(0.0, 12.0), vec2(area.width(), header_height));
        let content = Rect::from_min_max(pos2(area.left(), header_area.bottom() + 10.0), area.max - vec2(0.0, 12.0));
        inside(ui, header_area, Layout::top_down(Align::Min), |ui| header::show(ui, &mut scene));
        inside(ui, content, Layout::top_down(Align::Min), |ui| match scene.app.view.section {
            Section::Dashboard => cards::show(ui, &mut scene),
            Section::SideBrows => browser::show(ui, &mut scene),
            Section::SideBot => sidebot::show(ui, &mut scene),
        });
        dialogs::show(ui, &mut scene);
        // Ein Fenster darüber wäre sonst hinter der Webseite versteckt.
        if scene.app.view.dialog.is_some() || egui::Popup::is_any_open(ui.ctx()) {
            self.web_area = None;
        }
        app.tick();

        let now = crate::platform::sensors::local_time();
        ui.ctx().request_repaint_after(Duration::from_millis(1005 - u64::from(now.millisecond.min(999))));
    }

    /// Startbild bis zur ersten Messung.
    fn splash(&mut self, app: &Dashboard, ui: &Ui, theme: &Theme) {
        let logo = self.images.entry("logo".into()).or_insert_with(|| {
            let image = decode_image(LOGO, 256).unwrap_or(Image { width: 1, height: 1, rgba: vec![0; 4] });
            upload(ui.ctx(), "logo", &image)
        });
        let center = ui.max_rect().center();
        widgets::cover_image(ui, logo, Rect::from_center_size(center - vec2(0.0, 80.0), vec2(120.0, 120.0)), 24);
        for (offset, label, font, color) in [
            (16.0, "Dein System. Im Blick.", theme.bold(24.0), theme.text),
            (50.0, "Sensoren und Widgets werden gestartet …", theme.regular(13.0), theme.muted),
        ] {
            let position = center + vec2(0.0, offset);
            ui.painter().text(position, egui::Align2::CENTER_CENTER, app.text.t(label), font, color);
        }
        ui.ctx().request_repaint_after(Duration::from_millis(250));
    }

    /// Farbverlauf oder eigenes Bild.
    fn paint_background(&mut self, app: &Dashboard, ui: &Ui, theme: &Theme) {
        let area = ui.max_rect();
        let source = app.preferences.custom_background_image.as_deref().unwrap_or_default();
        if self.background.as_ref().is_none_or(|(length, _)| *length != source.len()) {
            let texture = decode_data_url(source).map(|image| upload(ui.ctx(), "hintergrund", &image));
            self.background = Some((source.len(), texture));
        }
        if let Some((_, Some(texture))) = &self.background {
            widgets::cover_image(ui, texture, area, 0);
            // Leicht abdunkeln, damit Schrift lesbar bleibt.
            ui.painter().rect_filled(area, 0, theme.background.gamma_multiply(0.45));
            return;
        }
        let highlight = mix(theme.glow, theme.background, if theme.light { 0.22 } else { 0.18 });
        let soft = mix(theme.glow, theme.background, 0.07);
        let mut mesh = Mesh::default();
        let mut corner = |pos, color: Color32| mesh.vertices.push(Vertex { pos, uv: WHITE_UV, color });
        corner(area.left_top(), highlight);
        corner(area.right_top(), soft);
        corner(area.right_bottom(), soft);
        corner(area.left_bottom(), theme.background);
        corner(area.center(), theme.background);
        for index in 0..4 {
            mesh.add_triangle(4, index, (index + 1) % 4);
        }
        ui.painter().add(Shape::mesh(mesh));
    }
}

fn decode_data_url(source: &str) -> Option<Image> {
    use base64::Engine;
    let (_, data) = source.split_once(";base64,")?;
    decode_image(&base64::engine::general_purpose::STANDARD.decode(data).ok()?, 1920)
}

fn handle_keys(app: &mut Dashboard, ui: &Ui) {
    let pressed = |modifiers, key| ui.input_mut(|input| input.consume_key(modifiers, key));
    if pressed(Modifiers::COMMAND, Key::K) && !matches!(app.view.dialog, Some(Dialog::Welcome)) {
        app.open(Dialog::QuickLauncher);
    }
    if app.view.section == Section::SideBrows && pressed(Modifiers::COMMAND, Key::L) {
        app.browser.focus_address = true;
    }
    // Offene Auswahllisten schließen sich selbst.
    if !egui::Popup::is_any_open(ui.ctx()) && pressed(Modifiers::NONE, Key::Escape) {
        app.escape();
    }
}
