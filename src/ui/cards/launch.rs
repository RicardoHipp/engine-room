//! Kacheln zum Öffnen: Webseiten, Apps und Zwischenablage.

use egui::{Align2, CursorIcon, Rect, Response, Sense, StrokeKind, TextureHandle, Ui, pos2, vec2};

use super::media::app_image;
use crate::app::backend::{Command, ImageSource};
use crate::app::{Dialog, SettingsTab};
use crate::model::format::web_url;
use crate::platform::shell;
use crate::ui::Scene;
use crate::ui::theme::{Theme, mix};
use crate::ui::widgets::{card_heading, cover_image, empty_state, link_button, muted, status};

const PREVIEW_CHARACTERS: usize = 100;

/// Kachel mit Bild oder Anfangsbuchstabe über dem Namen.
fn shortcut_tile(ui: &mut Ui, theme: &Theme, area: Rect, name: &str, picture: Option<TextureHandle>) -> Response {
    let response =
        ui.interact(area, ui.id().with(name).with(area.min.x as i32).with(area.min.y as i32), Sense::click());
    let fill = mix(theme.accent, theme.card_end, if response.hovered() { 0.28 } else { 0.08 });
    let border = if response.hovered() { theme.glow } else { theme.border };
    ui.painter().rect(area, 9, fill, egui::Stroke::new(1.0_f32, border), StrokeKind::Inside);
    let size = (area.height() * 0.42).clamp(16.0, 30.0);
    let badge = Rect::from_center_size(pos2(area.center().x, area.top() + area.height() * 0.38), vec2(size, size));
    match picture {
        Some(picture) => cover_image(ui, &picture, badge, 5),
        None => {
            ui.painter().rect_filled(badge, 7, mix(theme.accent, theme.card_end, 0.3));
            let letter = name.chars().next().unwrap_or('?').to_uppercase().to_string();
            ui.painter().text(badge.center(), Align2::CENTER_CENTER, letter, theme.bold(size * 0.5), theme.text);
        }
    }
    let mut job = egui::text::LayoutJob::simple_singleline(name.into(), theme.regular(10.5), theme.text);
    job.wrap = egui::text::TextWrapping::truncate_at_width(area.width() - 8.0);
    let label = ui.painter().layout_job(job);
    let position = pos2(area.center().x - label.size().x / 2.0, area.bottom() - label.size().y - 5.0);
    ui.painter().galley(position, label, theme.text);
    response.on_hover_cursor(CursorIcon::PointingHand)
}

/// Teilt den Rest der Kachel in 3 × 2 Felder.
fn tile_areas(ui: &mut Ui) -> impl Fn(usize) -> Rect + use<> {
    const GAP: f32 = 7.0;
    let height = (ui.available_height() - 8.0).max(90.0);
    let (area, _) = ui.allocate_exact_size(vec2(ui.available_width(), height), Sense::hover());
    let size = vec2((area.width() - 2.0 * GAP) / 3.0, (area.height() - GAP) / 2.0);
    move |index| {
        let offset = vec2((index % 3) as f32 * (size.x + GAP), (index / 3) as f32 * (size.y + GAP));
        Rect::from_min_size(area.min + offset, size)
    }
}

pub fn browser_shortcuts(ui: &mut Ui, scene: &mut Scene) {
    let (theme, language) = (scene.theme, scene.text);
    card_heading(ui, theme, language.t("Browser-Shortcuts"), |ui| status(ui, theme, "WEB"));
    if !scene.app.preferences.is_element_visible("browser-links") {
        return;
    }
    let shortcuts: Vec<(String, String)> = scene
        .app
        .preferences
        .browser_shortcuts
        .iter()
        .filter(|shortcut| !shortcut.title.trim().is_empty())
        .filter_map(|shortcut| Some((shortcut.title.trim().to_string(), web_url(&shortcut.url)?)))
        .collect();
    if shortcuts.is_empty() {
        empty_state(ui, theme, language.t("Links in den Einstellungen hinzufügen"));
        return;
    }
    let area = tile_areas(ui);
    // Beim Eintippen einer Adresse nicht für jeden Zwischenstand ein Symbol suchen.
    let editing = matches!(scene.app.view.dialog, Some(Dialog::Settings(_)));
    for (index, (title, address)) in shortcuts.iter().enumerate() {
        let picture = if editing {
            None
        } else {
            scene.image(&format!("web:{address}"), || ImageSource::Favicon(address.clone()))
        };
        if shortcut_tile(ui, theme, area(index), title, picture).on_hover_text(address).clicked() {
            let _ = shell::open_web(address);
        }
    }
}

pub fn quick_apps(ui: &mut Ui, scene: &mut Scene) {
    let (theme, language) = (scene.theme, scene.text);
    let mut open_settings = false;
    card_heading(ui, theme, language.t("App-Schnellstarter"), |ui| {
        open_settings = link_button(ui, theme, language.t("Einstellungen")).clicked();
    });
    if open_settings {
        scene.app.open(Dialog::Settings(SettingsTab::Quick));
    }
    if !scene.app.preferences.is_element_visible("quick-apps") {
        return;
    }
    let favorites = &scene.app.preferences.quick_app_favorites;
    let items: Vec<_> = favorites
        .iter()
        .filter_map(|id| scene.app.launch_items().iter().find(|item| item.id == *id))
        .cloned()
        .collect();
    if items.is_empty() {
        let waiting = !favorites.is_empty() && scene.app.data.start_menu.is_none();
        let hint = if waiting { "Startmenü wird durchsucht..." } else { "Apps in den Einstellungen auswählen" };
        empty_state(ui, theme, language.t(hint));
        return;
    }
    let area = tile_areas(ui);
    for (index, item) in items.iter().enumerate() {
        let picture = app_image(scene, item);
        if shortcut_tile(ui, theme, area(index), &item.name, picture).clicked() {
            let _ = shell::open(&item.path.to_string_lossy());
        }
    }
}

pub fn clipboard(ui: &mut Ui, scene: &mut Scene) {
    let (theme, language) = (scene.theme, scene.text);
    let mut clear = false;
    card_heading(ui, theme, language.t("Zwischenablage"), |ui| {
        clear = link_button(ui, theme, language.t("Leeren")).on_hover_text(language.t("Verlauf löschen")).clicked();
    });
    if clear {
        scene.app.clear_clipboard();
    }
    if scene.app.preferences.is_element_visible("clipboard-privacy") {
        muted(ui, theme, 10.5, language.t("Nur während Engine Room geöffnet ist · bleibt lokal"));
    }
    if !scene.app.preferences.is_element_visible("clipboard-history") {
        return;
    }
    if scene.app.data.clipboard.is_empty() {
        empty_state(ui, theme, language.t("Kopiere Text, um ihn hier zu merken."));
        return;
    }
    let mut chosen = None;
    ui.spacing_mut().item_spacing.y = 5.0;
    let count = scene.app.data.clipboard.len() as f32;
    let height = (ui.available_height() / count - 5.0).clamp(24.0, 34.0);
    for entry in &scene.app.data.clipboard {
        let (area, response) = ui.allocate_exact_size(vec2(ui.available_width(), height), Sense::click());
        let fill = if response.hovered() { mix(theme.accent, theme.field, 0.25) } else { theme.field };
        ui.painter().rect(area, 8, fill, theme.border_stroke(), StrokeKind::Inside);
        let mut job = egui::text::LayoutJob::simple_singleline(preview(entry), theme.regular(11.5), theme.text);
        job.wrap = egui::text::TextWrapping::truncate_at_width(area.width() - 20.0);
        let label = ui.painter().layout_job(job);
        ui.painter().galley(pos2(area.left() + 10.0, area.center().y - label.size().y / 2.0), label, theme.text);
        if response.on_hover_cursor(CursorIcon::PointingHand).on_hover_text(language.t("Erneut kopieren")).clicked() {
            chosen = Some(entry.clone());
        }
    }
    if let Some(text) = chosen {
        scene.app.backend.command(Command::CopyText(text));
    }
}

/// Einzeilige Vorschau.
fn preview(entry: &str) -> String {
    let mut text: String = entry.split_whitespace().collect::<Vec<_>>().join(" ");
    if text.chars().count() > PREVIEW_CHARACTERS {
        text = text.chars().take(PREVIEW_CHARACTERS).chain(['…']).collect();
    }
    text
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn preview_is_one_short_line() {
        assert_eq!(preview(" a\n b\tc "), "a b c");
        assert_eq!(preview(&"ä".repeat(150)).chars().count(), 101);
    }
}
