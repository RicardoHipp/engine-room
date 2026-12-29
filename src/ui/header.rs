//! Kopfzeile: Bereichswahl, Uhr, Datum, Menü und Fenstertasten.

use egui::{Align, Layout, Rect, Stroke, Ui, pos2, vec2};

use super::widgets::{IconShape, card_panel, fullscreen_button, icon, icon_button, inside};
use super::{Scene, Target};
use crate::app::{Dialog, SettingsTab, WindowRequest};
use crate::platform::{sensors, shell};

const WEEKDAYS: [&str; 7] = ["Sonntag", "Montag", "Dienstag", "Mittwoch", "Donnerstag", "Freitag", "Samstag"];

pub fn weekday_name(weekday: u16) -> &'static str {
    WEEKDAYS[usize::from(weekday) % 7]
}

/// Wochentag zu "2026-12-29" (Sonntag = 0).
pub fn weekday_of(date: &str) -> Option<(u16, u32, u32)> {
    let mut parts = date.split('-').map(|part| part.parse::<i64>().ok());
    let (year, month, day) = (parts.next()??, parts.next()??, parts.next()??);
    // Verfahren von Sakamoto.
    const OFFSETS: [i64; 12] = [0, 3, 2, 5, 0, 3, 5, 1, 4, 6, 2, 4];
    let shifted = if month < 3 { year - 1 } else { year };
    let offset = OFFSETS.get(usize::try_from(month - 1).ok()?)?;
    let weekday = (shifted + shifted / 4 - shifted / 100 + shifted / 400 + offset + day).rem_euclid(7);
    Some((weekday as u16, month as u32, day as u32))
}

pub fn height(width: f32) -> f32 {
    if width < 900.0 { 62.0 } else { 84.0 }
}

pub fn show(ui: &mut Ui, scene: &mut Scene) {
    let area = ui.max_rect();
    let compact = area.width() < 900.0;
    if scene.theme.glass {
        card_panel(ui, scene.theme, area);
    }
    let inner = if scene.theme.glass { area.shrink2(vec2(14.0, 0.0)) } else { area };
    let clock_area = paint_clock(ui, scene, inner, compact);

    let shape = if scene.theme.glass { IconShape::Square } else { IconShape::Circle };
    inside(ui, inner, Layout::left_to_right(Align::Center), |ui| {
        let hint = scene.text.t("Bereiche öffnen");
        let button = icon_button(ui, scene.theme, icon::SECTIONS, 38.0, shape, hint);
        scene.targets.insert(Target::SectionButton, button.rect);
        if button.clicked() {
            scene.app.open(Dialog::Sections);
        }
        if !scene.app.preferences.uses_classic_menu() {
            menu_button(ui, scene, shape);
        }
    });
    let right = Rect::from_min_max(pos2(clock_area.right() + 8.0, inner.top()), inner.max);
    inside(ui, right, Layout::right_to_left(Align::Center), |ui| {
        window_buttons(ui, scene);
        if !compact || right.width() > 330.0 {
            date(ui, scene);
        }
        if scene.app.preferences.uses_classic_menu() {
            classic_buttons(ui, scene);
        }
    });
}

/// Zeichnet die Uhr an ihrer eingestellten Stelle und liefert ihre Fläche.
fn paint_clock(ui: &Ui, scene: &Scene, area: Rect, compact: bool) -> Rect {
    let theme = scene.theme;
    let now = sensors::local_time();
    let size = if compact { 44.0 } else { 72.0 };
    let font = egui::FontId::new(size, theme.bold(1.0).family);
    let small = egui::FontId::new(size * 0.24, theme.bold(1.0).family);
    let layout = |text: String, font: &egui::FontId, color| ui.painter().layout_no_wrap(text, font.clone(), color);
    let hours = layout(format!("{:02}", now.hour), &font, theme.text);
    let colon = layout(":".into(), &font, theme.accent);
    let minutes = layout(format!("{:02}", now.minute), &font, theme.text);
    let seconds = layout(format!("{:02}", now.second), &small, theme.muted);
    let gap = size * 0.05;
    let width = hours.size().x + colon.size().x + minutes.size().x + seconds.size().x + 3.0 * gap;

    let percent = scene
        .app
        .view
        .arranging
        .as_ref()
        .map_or(scene.app.preferences.clock_position(), |arranging| arranging.clock_position);
    // Links bleibt Platz für Bereiche und Menü, rechts für Datum und Tasten.
    let left_limit = area.left() + if scene.app.preferences.uses_classic_menu() { 56.0 } else { 104.0 };
    let right_limit = (area.right() - 120.0 - theme.scaled(80.0) - width).max(left_limit);
    let left = (area.left() + area.width() * percent as f32 / 100.0 - width / 2.0).clamp(left_limit, right_limit);
    let top = area.center().y - hours.size().y / 2.0;
    let bottom = top + hours.size().y;
    let mut x = left;
    for galley in [&hours, &colon, &minutes] {
        ui.painter().galley(pos2(x, top), galley.clone(), theme.text);
        x += galley.size().x + gap;
    }
    ui.painter().galley(pos2(x, bottom - seconds.size().y - size * 0.22), seconds, theme.muted);
    Rect::from_min_size(pos2(left, top), vec2(width, hours.size().y))
}

/// Im Fenster hat schon die Titelleiste Tasten zum Minimieren und Schließen.
fn window_buttons(ui: &mut Ui, scene: &mut Scene) {
    let text = scene.text;
    let fullscreen = scene.app.view.fullscreen;
    let mut request = None;
    if fullscreen && icon_button(ui, scene.theme, icon::CLOSE, 34.0, IconShape::Square, text.t("Schließen")).clicked()
    {
        request = Some(WindowRequest::Hide);
    }
    if fullscreen_button(ui, scene.theme, fullscreen, text.t("Vollbild (Taskleiste ausblenden)")).clicked() {
        request = Some(WindowRequest::ToggleFullscreen);
    }
    if fullscreen
        && icon_button(ui, scene.theme, icon::MINIMIZE, 34.0, IconShape::Square, text.t("Minimieren")).clicked()
    {
        request = Some(WindowRequest::Minimize);
    }
    scene.app.window_requests.extend(request);
}

fn date(ui: &mut Ui, scene: &Scene) {
    let theme = scene.theme;
    let now = sensors::local_time();
    let weekday = scene.text.t(weekday_name(now.weekday)).to_uppercase();
    let date = format!("{:02}.{:02}.{}", now.day, now.month, now.year);
    let weekday = ui.painter().layout_job(super::widgets::spaced_text(&weekday, theme.bold(13.0), theme.text, 1.0));
    let date = ui.painter().layout_no_wrap(date, theme.regular(12.0), theme.text);
    ui.add_space(4.0);
    let size = vec2(weekday.size().x.max(date.size().x), weekday.size().y + date.size().y + 1.0);
    let (area, _) = ui.allocate_exact_size(size, egui::Sense::hover());
    ui.painter().galley(pos2(area.right() - date.size().x, area.top() + weekday.size().y + 1.0), date, theme.text);
    ui.painter().galley(pos2(area.right() - weekday.size().x, area.top()), weekday, theme.text);
    if !scene.app.preferences.uses_classic_menu() {
        return;
    }
    // Trennt das Datum von den Tasten der klassischen Kopfleiste.
    ui.add_space(4.0);
    let (line, _) = ui.allocate_exact_size(vec2(1.0, 34.0), egui::Sense::hover());
    ui.painter().vline(line.center().x, line.y_range(), Stroke::new(1.0_f32, theme.border));
    ui.add_space(4.0);
}

fn menu_button(ui: &mut Ui, scene: &mut Scene, shape: IconShape) {
    let button = icon_button(ui, scene.theme, icon::MENU, 38.0, shape, scene.text.t("Menü öffnen"));
    scene.targets.insert(Target::MenuButton, button.rect);
    if button.clicked() {
        scene.app.open(Dialog::Menu);
    }
}

/// "Klassische Kopfleiste": alle Aktionen als eigene Tasten.
fn classic_buttons(ui: &mut Ui, scene: &mut Scene) {
    let (theme, text) = (scene.theme, scene.text);
    let mut classic = |symbol, hint| icon_button(ui, theme, symbol, 34.0, IconShape::Square, hint);
    let settings = classic(icon::SETTINGS, text.t("Einstellungen"));
    scene.targets.insert(Target::MenuButton, settings.rect);
    if settings.clicked() {
        scene.app.open(Dialog::Settings(SettingsTab::General));
    }
    if classic(icon::STYLE, text.t("Stil ändern · Layout-Profile")).clicked() {
        scene.app.open(Dialog::Styles);
    }
    let game_mode = classic(icon::GAME, text.t("Spielmodus umschalten"));
    if game_mode.clicked() {
        scene.app.toggle_game_mode();
    }
    if classic(icon::TASK_MANAGER, text.t("Task-Manager öffnen")).clicked() {
        let _ = shell::open_task_manager();
    }
    if classic(icon::SEARCH, text.t("Schnellstarter (Strg+K)")).clicked() {
        scene.app.open(Dialog::QuickLauncher);
    }
    if scene.app.is_game_mode() {
        let dot = game_mode.rect.right_top() + vec2(-6.0, 6.0);
        ui.painter().circle_filled(dot, 4.0, theme.accent);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn finds_weekdays() {
        assert_eq!(weekday_of("2026-12-29"), Some((2, 12, 29)));
        assert_eq!(weekday_of("2028-02-29"), Some((2, 2, 29)));
        assert_eq!(weekday_of("x"), None);
    }
}
