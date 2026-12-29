//! SideBrows: Tabs, Adresszeile und die Fläche für die Webseite.

use egui::{Align, Key, Layout, Sense, Stroke, StrokeKind, Ui, vec2};

use super::Scene;
use super::widgets::{IconShape, button, icon, icon_button, one_line, text_field};
use crate::app::browser::{BrowserAction, START_PAGE};

const TAB_WIDTH: f32 = 190.0;

pub fn show(ui: &mut Ui, scene: &mut Scene) {
    tabs(ui, scene);
    ui.add_space(4.0);
    toolbar(ui, scene);
    ui.add_space(6.0);
    let area = ui.available_rect_before_wrap();
    ui.painter().rect(area, 6, scene.theme.field, scene.theme.border_stroke(), StrokeKind::Inside);
    *scene.web_area = Some(area.shrink(1.0));
}

fn tabs(ui: &mut Ui, scene: &mut Scene) {
    let theme = scene.theme;
    let (mut activate, mut close) = (None, None);
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 6.0;
        if icon_button(ui, theme, icon::ADD, 30.0, IconShape::Square, scene.text.t("Neuen Tab öffnen")).clicked() {
            scene.app.browser.open_tab(START_PAGE);
            scene.app.browser.focus_address = true;
        }
        let tab_height = (theme.line(12.0) + 8.0).max(30.0);
        let count = scene.app.browser.tabs.len().max(1) as f32;
        let width = (ui.available_width() / count - 6.0).clamp(60.0, theme.scaled(TAB_WIDTH));
        for tab in &scene.app.browser.tabs {
            let active = tab.id == scene.app.browser.active;
            let (area, response) = ui.allocate_exact_size(vec2(width, tab_height), Sense::click());
            let border = if active { theme.glow } else { theme.border };
            let fill = if active { theme.card_start } else { theme.field };
            ui.painter().rect(area, 9, fill, Stroke::new(1.0_f32, border), StrokeKind::Inside);
            super::widgets::inside(ui, area.shrink2(vec2(8.0, 2.0)), Layout::right_to_left(Align::Center), |ui| {
                if icon_button(ui, theme, icon::CLOSE, 20.0, IconShape::Plain, scene.text.t("Tab schließen")).clicked()
                {
                    close = Some(tab.id);
                }
                ui.with_layout(Layout::left_to_right(Align::Center), |ui| {
                    let title = if tab.title.is_empty() { scene.text.t("Neuer Tab") } else { &tab.title };
                    one_line(ui, theme.regular(12.0), theme.text, title);
                });
            });
            if response.clicked() {
                activate = Some(tab.id);
            }
        }
    });
    if let Some(id) = activate {
        scene.app.browser.activate(id);
    }
    if let Some(id) = close {
        scene.app.browser.close_tab(id);
    }
}

fn toolbar(ui: &mut Ui, scene: &mut Scene) {
    let (theme, text) = (scene.theme, scene.text);
    ui.horizontal(|ui| {
        ui.set_height(theme.field_height());
        let browser = &mut scene.app.browser;
        for (symbol, hint, action) in [
            (icon::BACK, text.t("Zurück"), BrowserAction::Back),
            (icon::FORWARD, text.t("Vorwärts"), BrowserAction::Forward),
            (icon::REFRESH, text.t("Neu laden"), BrowserAction::Reload),
        ] {
            if icon_button(ui, theme, symbol, 34.0, IconShape::Square, hint).clicked() {
                browser.act(action);
            }
        }
        let address_width = (ui.available_width() - theme.scaled(270.0)).max(120.0);
        let hint = text.t("Google suchen oder Webadresse eingeben");
        let field = ui.add_sized(
            [address_width, theme.field_height()],
            text_field(theme, &mut browser.address_input, hint, 2048),
        );
        let requested = std::mem::take(&mut browser.focus_address);
        if requested {
            field.request_focus();
        }
        // Wie in jedem Browser: ein Klick markiert die ganze Adresse.
        if requested || field.gained_focus() {
            let mut state = egui::TextEdit::load_state(ui.ctx(), field.id).unwrap_or_default();
            let end = egui::text::CCursor::new(browser.address_input.chars().count());
            state.cursor.set_char_range(Some(egui::text::CCursorRange::two(egui::text::CCursor::new(0), end)));
            state.store(ui.ctx(), field.id);
        }
        let entered = field.lost_focus() && ui.input(|input| input.key_pressed(Key::Enter));
        if button(ui, theme, text.t("Los")).clicked() || entered {
            browser.submit_address();
        }
        let state = match (browser.message, browser.active_tab()) {
            (Some(message), _) => text.t(message),
            (None, Some(tab)) if tab.loading => text.t("Wird geladen …"),
            (None, Some(tab)) if !tab.title.is_empty() => &tab.title,
            _ => text.t("Google · SideBrows"),
        };
        one_line(ui, theme.regular(12.0), theme.muted, state);
    });
}
