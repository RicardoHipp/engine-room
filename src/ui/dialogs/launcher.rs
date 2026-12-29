//! Spielebibliothek und Schnellstarter (Strg+K).

use egui::{Align, Key, Layout, Rect, ScrollArea, Sense, Ui, Vec2, vec2};

use super::{Side, list_row, two_line_height, window, window_header};
use crate::app::backend::ImageSource;
use crate::model::format::{google_search_url, web_url};
use crate::platform::shell;
use crate::services::apps::LaunchItem;
use crate::ui::Scene;
use crate::ui::cards::app_image;
use crate::ui::widgets::{button, cover_image, empty_state, fitted_text, muted, one_line, text_field};

const MAX_RESULTS: usize = 40;

/// Suchfeld, das beim Öffnen den Fokus bekommt.
fn search_field(ui: &mut Ui, scene: &mut Scene, hint: &str) {
    let field = ui.add(text_field(scene.theme, &mut scene.app.view.search, hint, 200));
    if std::mem::take(&mut scene.app.view.focus_search) {
        field.request_focus();
    }
}

pub fn library(ui: &mut Ui, scene: &mut Scene) {
    window(ui, scene, "bibliothek", Side::Center, vec2(720.0, 620.0), |ui, scene| {
        let (theme, language) = (scene.theme, scene.text);
        window_header(ui, scene, language.t("Deine installierten Spiele"), language.t("Spielebibliothek"));
        search_field(ui, scene, language.t("Spiele suchen..."));
        let query = scene.app.view.search.trim().to_lowercase();
        let Some(menu) = &scene.app.data.start_menu else {
            empty_state(ui, theme, language.t("Bibliothek wird geladen..."));
            return;
        };
        let total = menu.games.len();
        let games: Vec<_> = menu
            .games
            .iter()
            .filter(|game| {
                query.is_empty() || format!("{} {}", game.name, game.launcher_name()).to_lowercase().contains(&query)
            })
            .cloned()
            .collect();
        if games.is_empty() {
            let hint = if total == 0 { "Keine unterstützten Spiele gefunden." } else { "Keine passenden Spiele." };
            empty_state(ui, theme, language.t(hint));
            return;
        }
        let count =
            if games.len() == 1 { language.t("1 Spiel").into() } else { language.f("{} Spiele", &[&games.len()]) };
        muted(ui, theme, 11.5, &count);
        let launching = scene.app.data.launching.as_ref().map(|(name, _)| name.clone());
        ScrollArea::vertical().id_salt("spiele").auto_shrink(false).show(ui, |ui| {
            for game in &games {
                let icon_path = game.icon.clone();
                let picture = icon_path
                    .and_then(|path| scene.image(&format!("spiel:{}", game.id), || ImageSource::Program(vec![path])));
                let mut start = false;
                let row = list_row(ui, theme, two_line_height(theme, 13.0, 11.0, 52.0), false, |ui| {
                    picture_or_letter(ui, scene, picture, game.badge());
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        let is_starting = launching.as_deref() == Some(game.name.as_str());
                        start =
                            button(ui, theme, language.t(if is_starting { "Startet..." } else { "Starten" })).clicked();
                        names(ui, scene, &game.name, game.launcher_name());
                    });
                });
                if row.clicked() || start {
                    scene.app.launch_game(game);
                }
                ui.add_space(2.0);
            }
        });
    });
}

fn picture_or_letter(ui: &mut Ui, scene: &Scene, picture: Option<egui::TextureHandle>, letter: &str) {
    let (area, _) = ui.allocate_exact_size(Vec2::splat(scene.theme.scaled(32.0)), Sense::hover());
    match picture {
        Some(picture) => cover_image(ui, &picture, area, 6),
        None => {
            ui.painter().rect_filled(area, 8, scene.theme.field);
            let font = scene.theme.bold(14.0);
            fitted_text(ui, area.center(), letter, font, scene.theme.text, area.width() - 6.0);
        }
    }
    ui.add_space(4.0);
}

/// Name über einer kleinen Herkunftsangabe.
fn names(ui: &mut Ui, scene: &Scene, name: &str, detail: &str) {
    let area = ui.available_rect_before_wrap();
    let height = (scene.theme.line(13.0) + scene.theme.line(11.0)).max(36.0);
    let area = Rect::from_center_size(area.center(), vec2(area.width(), height));
    crate::ui::widgets::inside(ui, area, Layout::top_down(Align::Min), |ui| {
        ui.spacing_mut().item_spacing.y = 0.0;
        one_line(ui, scene.theme.bold(13.0), scene.theme.text, name);
        one_line(ui, scene.theme.regular(11.0), scene.theme.muted, detail);
    });
}

/// Ein Treffer im Schnellstarter.
enum Hit {
    Website { title: String, address: String },
    Search { address: String },
    Item(LaunchItem),
}

fn find_hits(scene: &Scene, query: &str) -> Vec<Hit> {
    let mut hits = Vec::new();
    if !query.is_empty() {
        hits.push(Hit::Search { address: google_search_url(query) });
    }
    let needle = query.to_lowercase();
    let websites = scene.app.preferences.browser_shortcuts.iter().filter_map(|shortcut| {
        let title = shortcut.title.trim();
        let matches = format!("{title} {}", shortcut.url).to_lowercase().contains(&needle);
        let address = web_url(&shortcut.url).filter(|_| matches && !title.is_empty())?;
        Some(Hit::Website { title: title.into(), address })
    });
    hits.extend(websites);
    let items = scene.app.launch_items().iter().filter(|item| item.name.to_lowercase().contains(&needle));
    hits.extend(items.take(MAX_RESULTS).cloned().map(Hit::Item));
    hits
}

pub fn quick_launcher(ui: &mut Ui, scene: &mut Scene) {
    window(ui, scene, "schnellstarter", Side::Center, vec2(660.0, 580.0), |ui, scene| {
        let (theme, language) = (scene.theme, scene.text);
        window_header(ui, scene, language.t("Schnellzugriff"), language.t("Schnellstarter"));
        search_field(ui, scene, language.t("Apps, Dateien oder Websites suchen..."));
        let query = scene.app.view.search.trim().to_string();
        let hits = find_hits(scene, &query);
        let state = match (scene.app.data.start_menu.is_some(), hits.is_empty(), query.is_empty()) {
            (false, ..) => language.t("Startmenü wird durchsucht...").to_string(),
            (true, true, _) => language.t("Keine passenden Startmenü-Einträge oder Websites.").to_string(),
            (true, false, true) => language.f("{} Schnellzugriffe", &[&hits.len()]),
            (true, false, false) => language.f("{} Treffer", &[&hits.len()]),
        };
        muted(ui, theme, 11.5, &state);
        let enter = ui.input(|input| input.key_pressed(Key::Enter));
        let mut chosen = (enter && !hits.is_empty()).then_some(0);
        ScrollArea::vertical().id_salt("treffer").auto_shrink(false).show(ui, |ui| {
            for (index, hit) in hits.iter().enumerate() {
                let (name, kind, symbol, picture) = match hit {
                    Hit::Website { title, address } => {
                        let picture = scene.image(&format!("web:{address}"), || ImageSource::Favicon(address.clone()));
                        (title.clone(), "Website", "↗", picture)
                    }
                    Hit::Search { .. } => (language.f("Im Web nach „{}“ suchen", &[&query]), "Websuche", "⌕", None),
                    Hit::Item(item) if item.is_app => (item.name.clone(), "App", "▣", app_image(scene, item)),
                    Hit::Item(item) => (item.name.clone(), "Datei oder Ordner", "▤", app_image(scene, item)),
                };
                let row = list_row(ui, theme, two_line_height(theme, 13.0, 11.0, 48.0), index == 0, |ui| {
                    picture_or_letter(ui, scene, picture, symbol);
                    names(ui, scene, &name, language.t(kind));
                });
                if row.clicked() {
                    chosen = Some(index);
                }
                ui.add_space(1.0);
            }
        });
        if let Some(hit) = chosen.and_then(|index| hits.get(index)) {
            let _ = match hit {
                Hit::Website { address, .. } | Hit::Search { address } => shell::open_web(address),
                Hit::Item(item) => shell::open(&item.path.to_string_lossy()),
            };
            scene.app.view.dialog = None;
        }
    });
}
