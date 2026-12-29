//! Das Kachelraster samt Warnleiste, Fußzeile und dem Modus zum Verschieben.

mod arrange;
mod claude;
mod launch;
mod media;
mod system;
mod weather;

pub use media::app_image;
pub use weather::symbol as weather_symbol;

use egui::containers::scroll_area::ScrollSource;
use egui::{Align, Layout, Rect, ScrollArea, Sense, Stroke, StrokeKind, Ui, UiBuilder, pos2, vec2};

use super::theme::mix;
use super::widgets::{button, card_panel, inside, one_line};
use super::{Scene, Target};
use crate::app::{Dialog, SettingsTab};
use crate::model::cards::Card;
use crate::model::layout::{
    GridLayout, MIN_WIDTH_FOR_SLOTS, Placement, SLOT_COLUMNS, SLOT_ROWS, slot_layout, smart_fit, span_of,
};
use crate::platform::shell;
const MENU_ENTRY_HEIGHT: f32 = 38.0;

const GAP: f32 = 12.0;
const FOOTER_HEIGHT: f32 = 26.0;
/// Ab da zählt ein Druck für egui nicht mehr als Klick.
const LONG_TOUCH_SECONDS: f64 = 0.8;
const WARNING_HEIGHT: f32 = 46.0;
/// Darunter wird das Raster höher als das Fenster und lässt sich rollen.
const MIN_CARD_HEIGHT: f32 = 196.0;
/// Platz für "Zurücksetzen" und "Speichern" beim Verschieben.
const ACTIONS_HEIGHT: f32 = 60.0;

pub const SUPPORT_LINKS: [(&str, &str); 3] = [
    ("Instagram", "https://www.instagram.com/sidekick.monitor"),
    ("TikTok", "https://www.tiktok.com/@sidekick.monitor"),
    ("Discord", "https://discord.gg/c92Y9UuRjg"),
];

pub fn show(ui: &mut Ui, scene: &mut Scene) {
    // Beim direkten Ziehen einer Karte bleibt alles andere, wie es ist.
    let is_editing = scene.app.view.arranging.as_ref().is_some_and(|arranging| !arranging.is_direct);
    if is_editing {
        arrange::toolbar(ui, scene);
    } else {
        warning_banner(ui, scene);
    }
    let area = ui.available_rect_before_wrap();
    let bottom_height = if is_editing {
        ACTIONS_HEIGHT + 6.0
    } else if scene.app.preferences.footer_hidden {
        0.0
    } else {
        FOOTER_HEIGHT + 6.0
    };
    let grid_area = Rect::from_min_max(area.min, pos2(area.right(), area.bottom() - bottom_height));
    let footer_area = Rect::from_min_max(pos2(area.left(), grid_area.bottom() + 6.0), area.max);

    let arranging = scene.app.view.arranging.as_ref();
    let arrangement = arranging.map_or_else(|| scene.app.arrangement(), |arranging| arranging.draft.clone());
    let visible = arrangement.visible_cards();
    let dual_gpu = scene.app.selected_gpus().len() > 1;
    let layout = if arranging.is_some() {
        let placements = visible
            .iter()
            .filter_map(|&card| {
                let slot = *arrangement.slots.get(card.key())?;
                let span = span_of(card, &arrangement.sizes);
                Some(Placement { card, column: slot % SLOT_COLUMNS, row: slot / SLOT_COLUMNS, span })
            })
            .collect();
        GridLayout { columns: SLOT_COLUMNS, rows: SLOT_ROWS, placements }
    } else {
        (grid_area.width() >= MIN_WIDTH_FOR_SLOTS)
            .then(|| {
                let any_hidden = !arrangement.hidden.is_empty();
                slot_layout(&visible, &arrangement.slots, &arrangement.sizes, any_hidden, arrangement.keep_gaps)
            })
            .flatten()
            .unwrap_or_else(|| {
                smart_fit(&visible, &arrangement.sizes, dual_gpu, grid_area.width(), grid_area.height(), GAP)
            })
    };

    scene.app.view.shown_cards.clone_from(&visible);
    if scene.app.view.arranging.is_none() {
        let fits_slots =
            grid_area.width() >= MIN_WIDTH_FOR_SLOTS && layout.columns <= SLOT_COLUMNS && layout.rows <= SLOT_ROWS;
        let shown = layout.placements.iter().filter(|_| fits_slots);
        scene.app.view.shown_slots =
            shown.map(|p| (p.card.key().to_string(), p.row * SLOT_COLUMNS + p.column)).collect();
    }

    let rows = layout.rows as f32;
    let row_height = ((grid_area.height() - GAP * (rows - 1.0)) / rows).max(MIN_CARD_HEIGHT);
    let column_width = (grid_area.width() - GAP * (layout.columns - 1) as f32) / layout.columns as f32;
    let cell = move |origin: egui::Pos2, column: usize, row: usize, span: usize| {
        let min = origin + vec2(column as f32 * (column_width + GAP), row as f32 * (row_height + GAP));
        Rect::from_min_size(min, vec2(span as f32 * column_width + (span - 1) as f32 * GAP, row_height))
    };
    inside(ui, grid_area, Layout::top_down(Align::Min), |ui| {
        ScrollArea::vertical().id_salt("raster").auto_shrink(false).show(ui, |ui| {
            let total = vec2(grid_area.width(), rows * row_height + GAP * (rows - 1.0));
            let (canvas, _) = ui.allocate_exact_size(total, Sense::hover());
            if scene.app.view.arranging.is_some() {
                arrange::grid(ui, scene, &layout.placements, |column, row, span| cell(canvas.min, column, row, span));
            } else {
                // Lässt sich das Raster rollen, gehört das Wischen mit dem Finger dem Rollen.
                let is_scrolling = total.y > grid_area.height() + 1.0 && ui.input(|input| input.any_touches());
                let is_movable = grid_area.width() >= MIN_WIDTH_FOR_SLOTS && !is_scrolling;
                for placement in &layout.placements {
                    let area = cell(canvas.min, placement.column, placement.row, placement.span);
                    if is_movable {
                        drag_surface(ui, scene, placement, area);
                    }
                    card(ui, scene, placement, area);
                    card_menu(ui, scene, placement, area);
                }
                for (column, row) in layout.gaps() {
                    let slot = is_movable.then_some(row * SLOT_COLUMNS + column);
                    let name = format!("luecke-{column}-{row}");
                    gap_menu(ui, scene, slot, &name, cell(canvas.min, column, row, 1));
                }
            }
        });
    });
    if is_editing {
        arrange::actions(ui, scene, footer_area);
    } else if !scene.app.preferences.footer_hidden {
        inside(ui, footer_area, Layout::top_down(Align::Center), |ui| footer(ui, scene));
        let hide = context_menu(ui, "fusszeile", footer_area, |ui| {
            menu_entry(ui, scene.theme, scene.text.t("Fußzeile ausblenden")).then_some(())
        });
        if hide.is_some() {
            scene.app.set_footer_visible(false);
        }
    }
}

/// Zeichnet eine Kachel; zu langer Inhalt lässt sich in ihr rollen.
fn card(ui: &mut Ui, scene: &mut Scene, placement: &Placement, area: Rect) {
    let card = placement.card;
    card_panel(ui, scene.theme, area);
    let target = match card {
        Card::Cpu => Some(Target::CpuCard),
        Card::Game => Some(Target::GameCard),
        Card::Network => Some(Target::NetworkCard),
        Card::QuickApps => Some(Target::QuickAppsCard),
        _ => None,
    };
    if let Some(target) = target {
        scene.targets.insert(target, area);
    }
    let is_tight = area.height() < scene.theme.scaled(200.0);
    let padding = if is_tight { vec2(14.0, 9.0) } else { vec2(16.0, 14.0) };
    let inner = area.shrink2(padding);
    let builder = UiBuilder::new().id_salt(card.key()).max_rect(inner).layout(Layout::top_down(Align::Min));
    ui.scope_builder(builder, |ui| {
        ui.set_clip_rect(inner.expand(4.0).intersect(ui.clip_rect()));
        if is_tight && scene.theme.font_scale > 1.0 {
            ui.spacing_mut().item_spacing.y = 2.0;
        }
        // Mit der Maus verschiebt Ziehen die ganze Kachel, siehe `drag_surface`.
        let scroll_source = ScrollSource { drag: ui.input(|input| input.any_touches()), ..ScrollSource::ALL };
        ScrollArea::vertical().auto_shrink(false).scroll_source(scroll_source).show(ui, |ui| {
            ui.set_min_height(inner.height() - 2.0);
            match card {
                Card::Cpu => system::cpu(ui, scene, placement.span > 1),
                Card::Memory => system::memory(ui, scene),
                Card::Network => system::network(ui, scene),
                Card::Gpu => system::gpu(ui, scene),
                Card::Disk => system::disks(ui, scene),
                Card::System => system::system(ui, scene),
                Card::Batteries => system::batteries(ui, scene),
                Card::Game => media::game(ui, scene),
                Card::Spotify => media::spotify(ui, scene),
                Card::Discord => media::discord(ui, scene),
                Card::Audio => media::audio(ui, scene),
                Card::Weather => weather::show(ui, scene),
                Card::BrowserShortcuts => launch::browser_shortcuts(ui, scene),
                Card::QuickApps => launch::quick_apps(ui, scene),
                Card::Clipboard => launch::clipboard(ui, scene),
                Card::Claude => claude::show(ui, scene),
            }
        });
    });
}

fn drag_id(name: &str) -> egui::Id {
    egui::Id::new(("kartenzug", name))
}

/// Fläche unter der Kachel: Wer sie an einer freien Stelle anfasst und zieht,
/// verschiebt sie. Knöpfe und Regler darüber behalten Vorrang.
fn drag_surface(ui: &Ui, scene: &mut Scene, placement: &Placement, area: Rect) {
    const THRESHOLD: f32 = 8.0;
    let surface = ui.interact(area, drag_id(placement.card.key()), Sense::click_and_drag());
    let moved = ui.input(|input| {
        let pointer = &input.pointer;
        pointer.press_origin().zip(pointer.latest_pos()).is_some_and(|(from, to)| from.distance(to) > THRESHOLD)
    });
    if surface.dragged_by(egui::PointerButton::Primary) && moved && !egui::Popup::is_any_open(ui.ctx()) {
        scene.app.start_moving(placement.card, arrange::grab_offset(ui, area, placement.span));
        ui.ctx().request_repaint();
    }
}

/// Auswahl im Rechtsklick-Menü des Rasters.
enum MenuChoice {
    Remove(Card),
    Arrange,
    ToggleSize(Card),
    Add(Card),
    AppTraffic,
    SmoothBars,
}

/// Rechtsklick oder langer Fingerdruck auf eine Kachel öffnet ihr Menü.
fn card_menu(ui: &Ui, scene: &mut Scene, placement: &Placement, area: Rect) {
    let card = placement.card;
    let choice = context_menu(ui, card.key(), area, |ui| {
        let (theme, text) = (scene.theme, scene.text);
        let mut choice = None;
        if scene.app.can_hide(card) && menu_entry(ui, theme, &text.f("{} entfernen", &[&text.t(card.title())])) {
            choice = Some(MenuChoice::Remove(card));
        }
        let addable = scene.app.addable_cards();
        if !addable.is_empty() {
            ui.spacing_mut().interact_size.y = MENU_ENTRY_HEIGHT;
            let label = egui::RichText::new(text.t("Karte hinzufügen")).font(theme.regular(13.5));
            let submenu = ui.menu_button(label, |ui| add_entries(ui, scene, &addable));
            choice = submenu.inner.flatten().or(choice);
        }
        if menu_entry(ui, theme, text.t("Karten verschieben")) {
            choice = Some(MenuChoice::Arrange);
        }
        let size_label = if placement.span > 1 { "Schmaler machen" } else { "Breiter machen" };
        if !card.is_always_wide() && menu_entry(ui, theme, text.t(size_label)) {
            choice = Some(MenuChoice::ToggleSize(card));
        }
        if card == Card::Network && menu_entry(ui, theme, text.t("Apps mit dem meisten Verkehr")) {
            choice = Some(MenuChoice::AppTraffic);
        }
        if matches!(card, Card::Cpu | Card::Memory | Card::Gpu) {
            let mark = if scene.app.preferences.has_smooth_bars() { " ✓" } else { "" };
            if menu_entry(ui, theme, &format!("{}{mark}", text.t("Balken sanft bewegen"))) {
                choice = Some(MenuChoice::SmoothBars);
            }
        }
        choice
    });
    apply_choice(scene, choice, None);
}

/// Auf einem freien Platz bietet das Menü gleich die ausgeblendeten Karten an.
fn gap_menu(ui: &Ui, scene: &mut Scene, slot: Option<usize>, name: &str, area: Rect) {
    let addable = scene.app.addable_cards();
    if addable.is_empty() {
        return;
    }
    let choice = context_menu(ui, name, area, |ui| {
        let title = egui::RichText::new(scene.text.t("Karte hinzufügen")).font(scene.theme.bold(13.5));
        ui.label(title.color(scene.theme.muted));
        add_entries(ui, scene, &addable)
    });
    apply_choice(scene, choice, slot);
}

fn add_entries(ui: &mut Ui, scene: &Scene, addable: &[Card]) -> Option<MenuChoice> {
    let max_height = ui.ctx().content_rect().height() - 60.0;
    let mut choice = None;
    ScrollArea::vertical().max_height(max_height).show(ui, |ui| {
        for &card in addable {
            if menu_entry(ui, scene.theme, scene.text.t(card.title())) {
                choice = Some(MenuChoice::Add(card));
            }
        }
    });
    choice
}

fn apply_choice(scene: &mut Scene, choice: Option<MenuChoice>, slot: Option<usize>) {
    match choice {
        Some(MenuChoice::Remove(card)) => scene.app.hide_card(card),
        Some(MenuChoice::SmoothBars) => {
            let smooth = !scene.app.preferences.has_smooth_bars();
            scene.app.set_smooth_bars(smooth);
        }
        Some(MenuChoice::AppTraffic) => scene.app.open_app_traffic(),
        Some(MenuChoice::Arrange) => scene.app.start_arranging(),
        Some(MenuChoice::ToggleSize(card)) => scene.app.toggle_card_size(card),
        Some(MenuChoice::Add(card)) => scene.app.add_card(card, slot),
        None => {}
    }
}

fn menu_entry(ui: &mut Ui, theme: &crate::ui::theme::Theme, label: &str) -> bool {
    let label = egui::RichText::new(label).font(theme.regular(13.5));
    ui.add(egui::Button::new(label).min_size(vec2(180.0, MENU_ENTRY_HEIGHT))).clicked()
}

/// Menü, das auf Rechtsklick oder langen Fingerdruck aufgeht. Liefert, was
/// `content` als Auswahl meldet.
fn context_menu<T>(ui: &Ui, name: &str, area: Rect, content: impl FnOnce(&mut Ui) -> Option<T>) -> Option<T> {
    // Die Fläche fängt selbst nichts ab, damit die Knöpfe darin bedienbar bleiben.
    let surface = ui.interact(area, egui::Id::new(("kontextmenue", name)), Sense::hover());
    let requested = ui.rect_contains_pointer(area)
        && (ui.input(|input| input.pointer.secondary_clicked()) || is_long_touch(ui, drag_id(name)));
    egui::Popup::menu(&surface)
        .open_memory(requested.then_some(egui::SetOpenCommand::Bool(true)))
        .at_pointer_fixed()
        .show(content)
        .and_then(|menu| menu.inner)
}

/// Finger ruht auf der Stelle. Wer gerade einen Regler hält, will kein Menü.
fn is_long_touch(ui: &Ui, surface: egui::Id) -> bool {
    let resting = ui.input(|input| {
        let pointer = &input.pointer;
        let moved = pointer.press_origin().zip(pointer.latest_pos()).map(|(from, to)| from.distance(to));
        input.any_touches()
            && pointer.primary_down()
            && moved.is_some_and(|distance| distance < 8.0)
            && pointer.press_start_time().is_some_and(|start| input.time - start > LONG_TOUCH_SECONDS)
    });
    resting && ui.ctx().dragged_id().is_none_or(|dragged| dragged == surface)
}

fn warning_banner(ui: &mut Ui, scene: &mut Scene) {
    let warnings = scene.app.warnings();
    if warnings.is_empty() {
        return;
    }
    let (theme, text) = (scene.theme, scene.text);
    let message = warnings
        .iter()
        .map(|warning| {
            let label = translate_label(scene, &warning.label);
            let value = format!("{:.0} {}", warning.value, warning.unit);
            let limit = format!("{} {}", warning.threshold, warning.unit);
            text.f("{}: {} (Grenzwert {})", &[&label, &value, &limit])
        })
        .collect::<Vec<_>>()
        .join(" · ");
    let (area, _) = ui.allocate_exact_size(vec2(ui.available_width(), WARNING_HEIGHT), Sense::hover());
    let fill = mix(theme.warning, theme.card_end, 0.22);
    ui.painter().rect(area, 12, fill, Stroke::new(1.0_f32, theme.warning.gamma_multiply(0.6)), StrokeKind::Inside);
    let badge = pos2(area.left() + 26.0, area.center().y);
    ui.painter().circle_filled(badge, 12.0, theme.warning.gamma_multiply(0.3));
    let highlight = if theme.light { mix(egui::Color32::BLACK, theme.warning, 0.45) } else { theme.warning };
    ui.painter().text(badge, egui::Align2::CENTER_CENTER, "!", theme.bold(15.0), highlight);
    let inner = Rect::from_min_max(pos2(area.left() + 50.0, area.top()), area.max - vec2(12.0, 0.0));
    inside(ui, inner, Layout::right_to_left(Align::Center), |ui| {
        if button(ui, theme, text.t("Warnungen anpassen")).clicked() {
            scene.app.open(Dialog::Settings(SettingsTab::Warnings));
        }
        ui.with_layout(Layout::left_to_right(Align::Center), |ui| {
            ui.label(egui::RichText::new(text.t("Systemwarnung")).font(theme.bold(12.5)).color(highlight));
            one_line(ui, theme.regular(12.0), theme.text, &message);
        });
    });
    ui.add_space(4.0);
}

/// "GPU 1-Auslastung" und "Datenträger C:" enthalten veränderliche Teile.
fn translate_label(scene: &Scene, label: &str) -> String {
    if let Some(mount) = label.strip_prefix("Datenträger ") {
        return scene.text.f("Datenträger {}", &[&mount.trim_end_matches(':')]);
    }
    if let Some(number) = label.strip_prefix("GPU ").and_then(|rest| rest.strip_suffix("-Auslastung")) {
        return scene.text.f("GPU {}-Auslastung", &[&number]);
    }
    scene.text.t(label).to_string()
}

fn footer(ui: &mut Ui, scene: &Scene) {
    let (theme, text) = (scene.theme, scene.text);
    let measure = |content: &str, font| ui.painter().layout_no_wrap(content.into(), font, theme.text).size().x;
    let (question, thanks) = (text.t("Vorlage: Sidekick Monitor von PilzNagel."), text.t("Unterstütze das Original"));
    let mut width = measure(question, theme.regular(12.0)) + measure(thanks, theme.bold(12.0));
    width += SUPPORT_LINKS.iter().map(|(name, _)| measure(name, theme.regular(12.0))).sum::<f32>() + 4.0 * 14.0;
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 14.0;
        ui.add_space(((ui.available_width() - width) / 2.0 - 14.0).max(0.0));
        super::widgets::text(ui, theme, 12.0, question);
        super::widgets::strong(ui, theme, 12.0, thanks);
        support_links(ui, scene);
    });
}

pub fn support_links(ui: &mut Ui, scene: &Scene) {
    for (name, address) in SUPPORT_LINKS {
        let label = egui::RichText::new(name).font(scene.theme.regular(12.0));
        if ui.link(label).clicked() {
            let _ = shell::open_web(address);
        }
    }
}
