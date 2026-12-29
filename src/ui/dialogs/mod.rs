//! Fenster, die über dem Dashboard liegen.

mod info;
mod launcher;
mod menu;
mod settings;
mod sidebot_settings;
mod welcome;

use egui::{Align, Align2, Color32, CornerRadius, Frame, Layout, Margin, Modal, Sense, Ui, Vec2, vec2};

use super::Scene;
use super::theme::Theme;
use super::widgets::{IconShape, eyebrow, icon, icon_button, title};
use crate::app::Dialog;

pub fn show(ui: &mut Ui, scene: &mut Scene) {
    let Some(dialog) = scene.app.view.dialog else {
        return;
    };
    match dialog {
        Dialog::Menu => menu::menu(ui, scene),
        Dialog::Sections => menu::sections(ui, scene),
        Dialog::Styles => menu::styles(ui, scene),
        Dialog::Settings(tab) => settings::show(ui, scene, tab),
        Dialog::SideBotSettings => sidebot_settings::show(ui, scene),
        Dialog::History(kind) => info::history(ui, scene, kind),
        Dialog::Forecast => info::forecast(ui, scene),
        Dialog::Update => info::update(ui, scene),
        Dialog::AppTraffic => info::app_traffic(ui, scene),
        Dialog::Thanks => info::thanks(ui, scene),
        Dialog::Library => launcher::library(ui, scene),
        Dialog::QuickLauncher => launcher::quick_launcher(ui, scene),
        Dialog::Welcome => welcome::welcome(ui, scene),
        Dialog::Tutorial(step) => welcome::tutorial(ui, scene, step),
    }
}

/// Wo ein Fenster am Rand oder in der Mitte sitzt.
#[derive(Clone, Copy, PartialEq)]
enum Side {
    Left,
    Center,
    Right,
}

/// Öffnet ein Fenster mit abgedunkeltem Hintergrund. Ein Klick daneben
/// schließt es. Seitenleisten nehmen die ganze Höhe ein.
fn window<T>(
    ui: &Ui,
    scene: &mut Scene,
    name: &str,
    side: Side,
    size: Vec2,
    content: impl FnOnce(&mut Ui, &mut Scene) -> T,
) -> T {
    let screen = ui.max_rect();
    let theme = scene.theme;
    // Mit der Schrift wächst auch das Fenster, damit nicht jede Zeile umbricht.
    const MAX_WIDTH: f32 = 1300.0;
    let size = vec2(theme.scaled(size.x).min(MAX_WIDTH), theme.scaled(size.y));
    let id = egui::Id::new(("fenster", name));
    let (anchor, height, radius) = match side {
        Side::Left => (Align2::LEFT_TOP, screen.height(), CornerRadius::ZERO),
        Side::Right => (Align2::RIGHT_TOP, screen.height(), CornerRadius::ZERO),
        Side::Center => (Align2::CENTER_CENTER, size.y.min(screen.height() - 32.0), CornerRadius::same(18)),
    };
    let width = size.x.min(screen.width() - 24.0);
    const PADDING: f32 = 22.0;
    let frame = Frame::new()
        .fill(theme.card_end)
        .stroke(theme.border_stroke())
        .corner_radius(radius)
        .inner_margin(Margin::same(PADDING as i8));
    let response = Modal::new(id)
        .area(Modal::default_area(id).anchor(anchor, Vec2::ZERO))
        .backdrop_color(Color32::from_black_alpha(150))
        .frame(frame)
        .show(ui.ctx(), |ui| {
            let inner = vec2(width, height) - Vec2::splat(2.0 * PADDING + 2.0);
            ui.allocate_ui_with_layout(inner, Layout::top_down(Align::Min), |ui| {
                ui.set_min_size(inner);
                ui.set_max_size(inner);
                content(ui, scene)
            })
            .inner
        });
    if response.backdrop_response.clicked() && scene.app.view.dialog != Some(Dialog::Welcome) {
        scene.app.view.dialog = None;
    }
    response.inner
}

/// Kopf mit kleiner Überschrift, Titel und Schließen-Knopf.
fn window_header(ui: &mut Ui, scene: &mut Scene, small: &str, large: &str) {
    let theme = scene.theme;
    let width = ui.available_width();
    let height = (theme.line(10.5) + theme.line(21.0) + 3.0).max(44.0);
    ui.allocate_ui_with_layout(vec2(width, height), Layout::right_to_left(Align::Min), |ui| {
        if icon_button(ui, theme, icon::CLOSE, 34.0, IconShape::Square, scene.text.t("Schließen")).clicked() {
            scene.app.view.dialog = None;
        }
        ui.with_layout(Layout::top_down(Align::Min), |ui| {
            ui.spacing_mut().item_spacing.y = 3.0;
            eyebrow(ui, theme, small);
            title(ui, theme, large);
        });
    });
    ui.add_space(8.0);
}

/// Umrandeter Abschnitt.
fn section<T>(ui: &mut Ui, theme: &Theme, content: impl FnOnce(&mut Ui) -> T) -> T {
    let result = Frame::new()
        .fill(super::theme::mix(theme.accent, theme.card_end, 0.05))
        .stroke(egui::Stroke::new(1.0_f32, theme.border.gamma_multiply(0.6)))
        .corner_radius(12)
        .inner_margin(Margin::same(14))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            content(ui)
        })
        .inner;
    ui.add_space(4.0);
    result
}

/// Höhe einer [`list_row`] mit Name über kleiner Angabe; `minimum` gilt bei
/// normaler Schrift.
fn two_line_height(theme: &Theme, name: f32, detail: f32, minimum: f32) -> f32 {
    (theme.line(name) + theme.line(detail) + 18.0).max(minimum)
}

/// Zeile über die ganze Breite, die sich anklicken lässt.
fn list_row(
    ui: &mut Ui,
    theme: &Theme,
    height: f32,
    highlighted: bool,
    content: impl FnOnce(&mut Ui),
) -> egui::Response {
    let (area, response) = ui.allocate_exact_size(vec2(ui.available_width(), height), Sense::click());
    let amount = if response.hovered() {
        0.28
    } else if highlighted {
        0.2
    } else {
        0.05
    };
    let border = if highlighted || response.hovered() { theme.glow } else { theme.border.gamma_multiply(0.6) };
    let fill = super::theme::mix(theme.accent, theme.card_end, amount);
    ui.painter().rect(area, 10, fill, egui::Stroke::new(1.0_f32, border), egui::StrokeKind::Inside);
    super::widgets::inside(ui, area.shrink2(vec2(12.0, 4.0)), Layout::left_to_right(Align::Center), content);
    response.on_hover_cursor(egui::CursorIcon::PointingHand)
}
