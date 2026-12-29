//! Karten verschieben, ausblenden und vergrößern.

use egui::{Align, Align2, Color32, CursorIcon, Id, Layout, Rect, Sense, Stroke, StrokeKind, Ui, pos2, vec2};

use crate::model::cards::{Card, ordered_cards};
use crate::model::layout::{Placement, SLOT_COLUMNS, SLOT_ROWS, span_of};
use crate::model::settings::{DEFAULT_CLOCK_POSITION, MAX_CLOCK_POSITION, MIN_CLOCK_POSITION};
use crate::ui::Scene;
use crate::ui::widgets::{
    IconShape, button, card_panel, icon, icon_button, inside, one_line, primary_button, slider, strong, text,
};

/// Leiste über dem Raster: Uhrposition und ausgeblendete Karten.
pub fn toolbar(ui: &mut Ui, scene: &mut Scene) {
    let (theme, language) = (scene.theme, scene.text);
    let Some(arranging) = &mut scene.app.view.arranging else {
        return;
    };
    ui.horizontal(|ui| {
        ui.set_height(theme.button_height().max(36.0));
        text(ui, theme, 12.5, language.t("Uhrzeitposition"));
        let mut position = arranging.clock_position as f32;
        let limits = MIN_CLOCK_POSITION as f32..=MAX_CLOCK_POSITION as f32;
        ui.allocate_ui(vec2(240.0, 20.0), |ui| {
            if slider(ui, theme, &mut position, limits, true).changed() {
                arranging.clock_position = position as u32;
            }
        });
        if button(ui, theme, language.t("Zentrieren")).clicked() {
            arranging.clock_position = DEFAULT_CLOCK_POSITION;
        }
        let hidden: Vec<Card> =
            ordered_cards(&arranging.draft.order).into_iter().filter(|&card| arranging.draft.is_hidden(card)).collect();
        if !hidden.is_empty() {
            ui.add_space(16.0);
            text(ui, theme, 12.5, language.t("Einblenden:"));
            egui::ScrollArea::horizontal().id_salt("ausgeblendet").show(ui, |ui| {
                for card in hidden {
                    if button(ui, theme, language.t(card.title())).clicked() {
                        arranging.show(card);
                    }
                }
            });
        }
    });
    ui.add_space(4.0);
}

pub fn grid(ui: &mut Ui, scene: &mut Scene, placements: &[Placement], cell: impl Fn(usize, usize, usize) -> Rect) {
    let theme = scene.theme;
    let language = scene.text;
    let slot_stroke = Stroke::new(1.0_f32, theme.border.gamma_multiply(0.7));
    for row in 0..SLOT_ROWS {
        for column in 0..SLOT_COLUMNS {
            let area = cell(column, row, 1);
            let corners = [area.left_top(), area.right_top(), area.right_bottom(), area.left_bottom(), area.left_top()];
            ui.painter().extend(egui::Shape::dashed_line(&corners, slot_stroke, 6.0, 5.0));
        }
    }
    // Größe und Knöpfe zuerst lesen, damit die gezogene Karte oben liegt.
    for placement in placements {
        let area = cell(placement.column, placement.row, placement.span);
        super::card(ui, scene, placement.card, area);
        controls(ui, scene, placement.card, area);
    }

    let Some(arranging) = &mut scene.app.view.arranging else {
        return;
    };
    let Some(dragged) = arranging.dragged else {
        return;
    };
    // Ein Finger ist beim Loslassen schon weg; `interact_pos` kennt seine letzte Stelle noch.
    let Some(pointer) = ui.input(|input| input.pointer.interact_pos()) else {
        if arranging.is_direct {
            scene.app.view.arranging = None;
        }
        return;
    };
    ui.ctx().set_cursor_icon(CursorIcon::Grabbing);
    let hovered = (0..SLOT_ROWS)
        .flat_map(|row| (0..SLOT_COLUMNS).map(move |column| (column, row)))
        .find(|&(column, row)| cell(column, row, 1).expand(6.0).contains(pointer));
    // Die Karte bleibt unter dem Zeiger, wo sie angefasst wurde.
    let span = span_of(dragged, &arranging.draft.sizes);
    let target =
        hovered.map(|(column, row)| (column.saturating_sub(arranging.grab_offset).min(SLOT_COLUMNS - span), row));
    if let Some((column, row)) = target {
        ui.painter().rect_stroke(cell(column, row, span), 14, Stroke::new(3.0_f32, theme.glow), StrokeKind::Inside);
    }
    // Schild am Mauszeiger.
    let label = Rect::from_min_size(pointer + vec2(12.0, 8.0), vec2(theme.scaled(170.0), theme.scaled(36.0)));
    card_panel(ui, theme, label);
    ui.painter().text(label.center(), Align2::CENTER_CENTER, language.t(dragged.title()), theme.bold(13.0), theme.text);
    if !ui.input(|input| input.pointer.any_down()) {
        arranging.dragged = None;
        let previous = arranging.draft.slots.clone();
        if let Some((column, row)) = target {
            arranging.move_to(dragged, row * SLOT_COLUMNS + column);
        }
        if arranging.is_direct {
            if arranging.draft.slots == previous {
                scene.app.view.arranging = None;
            } else {
                scene.app.finish_arranging();
            }
        }
    }
}

/// Spalte innerhalb der Karte, in der die Maustaste gedrückt wurde.
pub fn grab_offset(ui: &Ui, area: Rect, span: usize) -> usize {
    let origin = ui.input(|input| input.pointer.press_origin()).unwrap_or(area.min);
    let column = (origin.x - area.left()) / area.width() * span as f32;
    (column.max(0.0) as usize).min(span - 1)
}

/// Legt eine Leiste mit Griff und Knöpfen über eine Karte; ihr Inhalt ist
/// solange gesperrt.
fn controls(ui: &mut Ui, scene: &mut Scene, card: Card, area: Rect) {
    let (theme, language) = (scene.theme, scene.text);
    let Some(arranging) = &mut scene.app.view.arranging else {
        return;
    };
    if arranging.is_direct {
        if arranging.dragged == Some(card) {
            ui.painter().rect_filled(area, theme.radius, Color32::from_black_alpha(140));
        }
        return;
    }
    let id = Id::new(("anordnen", card.key()));
    let surface = ui.interact(area, id, Sense::click_and_drag()).on_hover_cursor(CursorIcon::Grab);
    if arranging.dragged == Some(card) {
        ui.painter().rect_filled(area, theme.radius, Color32::from_black_alpha(140));
    }
    ui.painter().rect_stroke(area, theme.radius, Stroke::new(1.5_f32, theme.glow), StrokeKind::Inside);
    if surface.drag_started() {
        arranging.grab(card, grab_offset(ui, area, span_of(card, &arranging.draft.sizes)));
    }

    // Reicht so weit hinunter, dass kein Karteninhalt darunter hervorschaut.
    let bar = Rect::from_min_max(
        pos2(area.left() + 8.0, area.bottom() - theme.button_height().max(32.0) - 13.0),
        area.max - vec2(8.0, 5.0),
    );
    ui.painter().rect(bar, 10, theme.background, theme.border_stroke(), StrokeKind::Inside);
    inside(ui, bar.shrink2(vec2(6.0, 4.0)), Layout::left_to_right(Align::Center), |ui| {
        let grip = format!("⠿ {}", language.t("Ziehen"));
        let grip = egui::RichText::new(grip).font(theme.bold(12.5)).color(theme.text);
        let handle = ui.add(egui::Button::new(grip).sense(Sense::click_and_drag())).on_hover_cursor(CursorIcon::Grab);
        if handle.drag_started() {
            arranging.grab(card, 0);
        }
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            let hint = language.t("Größe ändern");
            if !card.is_always_wide() && icon_button(ui, theme, icon::RESIZE, 30.0, IconShape::Square, hint).clicked() {
                arranging.toggle_size(card);
            }
            if button(ui, theme, language.t("Ausblenden")).clicked() {
                arranging.hide(card);
            }
        });
    });
}

/// "Zurücksetzen" und "Speichern" unter dem Raster.
pub fn actions(ui: &mut Ui, scene: &mut Scene, area: Rect) {
    let (theme, language) = (scene.theme, scene.text);
    let bar = Rect::from_center_size(pos2(area.center().x, area.center().y), vec2(theme.scaled(620.0), 56.0));
    egui::Area::new(Id::new("anordnen-aktionen")).order(egui::Order::Foreground).fixed_pos(bar.min).show(
        ui.ctx(),
        |ui| {
            ui.set_min_size(bar.size());
            card_panel(ui, theme, bar);
            let mut save = false;
            if let Some(arranging) = &mut scene.app.view.arranging {
                inside(ui, bar.shrink2(vec2(14.0, 6.0)), Layout::right_to_left(Align::Center), |ui| {
                    save = primary_button(ui, theme, language.t("Speichern")).clicked();
                    if button(ui, theme, language.t("Zurücksetzen")).clicked() {
                        arranging.reset();
                    }
                    ui.with_layout(Layout::left_to_right(Align::Center), |ui| match arranging.message {
                        Some(message) => drop(one_line(ui, theme.regular(12.0), theme.error, language.t(message))),
                        None => drop(strong(ui, theme, 13.0, language.t("Karten verschieben"))),
                    });
                });
            }
            if save {
                scene.app.finish_arranging();
            }
        },
    );
}
