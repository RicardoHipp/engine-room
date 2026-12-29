//! Seitenleisten: Hauptmenü, Bereichswahl und Layout-Profile.

use egui::{Align, Layout, Ui, vec2};

use super::{Side, list_row, two_line_height, window, window_header};
use crate::app::{Dialog, Section, SettingsTab};
use crate::platform::shell;
use crate::ui::Scene;
use crate::ui::cards::support_links;
use crate::ui::widgets::{button, icon, muted, one_line, paint_switch, select, strong, text, text_field};

/// Zeile mit Symbol, Titel und Erklärung.
fn entry(ui: &mut Ui, scene: &Scene, symbol: &str, title: &str, detail: &str, active: bool) -> egui::Response {
    let theme = scene.theme;
    let response = list_row(ui, theme, two_line_height(theme, 13.5, 11.0, 56.0), active, |ui| {
        ui.label(egui::RichText::new(symbol).font(theme.icon(theme.scaled(18.0))).color(theme.text));
        ui.add_space(6.0);
        ui.with_layout(Layout::top_down(Align::Min), |ui| {
            ui.spacing_mut().item_spacing.y = 1.0;
            ui.add_space(6.0);
            strong(ui, theme, 13.5, title);
            one_line(ui, theme.regular(11.0), theme.muted, detail);
        });
    });
    ui.add_space(2.0);
    response
}

/// Auf der Seite, auf der auch die Taste dazu sitzt.
fn menu_side(scene: &Scene) -> Side {
    if scene.app.preferences.uses_classic_menu() { Side::Right } else { Side::Left }
}

pub fn menu(ui: &mut Ui, scene: &mut Scene) {
    window(ui, scene, "menue", menu_side(scene), vec2(360.0, 0.0), |ui, scene| {
        let language = scene.text;
        window_header(ui, scene, "Engine Room", language.t("Menü"));
        let settings =
            entry(ui, scene, icon::SETTINGS, language.t("Einstellungen"), language.t("Engine Room anpassen"), false);
        if settings.clicked() {
            scene.app.open(Dialog::Settings(SettingsTab::General));
        }
        if entry(ui, scene, icon::STYLE, language.t("Stil ändern"), language.t("Layout-Profile"), false).clicked() {
            scene.app.open(Dialog::Styles);
        }
        let tasks =
            entry(ui, scene, icon::TASK_MANAGER, language.t("Taskmanager"), language.t("Prozesse und Leistung"), false);
        if tasks.clicked() {
            scene.app.view.dialog = None;
            let _ = shell::open_task_manager();
        }
        let detail = language.t("Apps, Dateien und Websites · Strg+K");
        if entry(ui, scene, icon::SEARCH, language.t("App-Schnellstarter"), detail, false).clicked() {
            scene.app.open(Dialog::QuickLauncher);
        }
        let active = scene.app.is_game_mode();
        let detail = language.t(if active { "Aktiv · seltener messen" } else { "Aus · normale Messung" });
        let game_mode = entry(ui, scene, icon::GAME, language.t("Spielmodus"), detail, active);
        let track = egui::Rect::from_center_size(
            egui::pos2(game_mode.rect.right() - 36.0, game_mode.rect.center().y),
            vec2(42.0, 24.0),
        );
        paint_switch(ui.painter(), scene.theme, track, active);
        if game_mode.clicked() {
            scene.app.toggle_game_mode();
        }
        ui.with_layout(Layout::bottom_up(Align::Min), |ui| {
            ui.horizontal(|ui| support_links(ui, scene));
            muted(ui, scene.theme, 11.5, language.t("Vorlage: Sidekick Monitor von PilzNagel."));
        });
    });
}

pub fn sections(ui: &mut Ui, scene: &mut Scene) {
    window(ui, scene, "bereiche", Side::Left, vec2(300.0, 0.0), |ui, scene| {
        let language = scene.text;
        window_header(ui, scene, "Engine Room", language.t("Bereiche"));
        let current = scene.app.view.section;
        for (section, symbol, title, detail) in [
            (Section::Dashboard, icon::GRID, "Dashboard", "Systemwerte und Kacheln"),
            (Section::SideBrows, icon::GLOBE, "SideBrows", "Im Web surfen"),
            (Section::SideBot, icon::SPARKLE, "SideBot", "Dein KI-Assistent"),
        ] {
            if entry(ui, scene, symbol, title, language.t(detail), section == current).clicked() {
                scene.app.show_section(section);
            }
        }
    });
}

pub fn styles(ui: &mut Ui, scene: &mut Scene) {
    window(ui, scene, "stil", menu_side(scene), vec2(380.0, 0.0), |ui, scene| {
        let (theme, language) = (scene.theme, scene.text);
        window_header(ui, scene, language.t("Layout Profile"), language.t("Stil ändern"));
        let profiles: Vec<(String, String)> = scene
            .app
            .preferences
            .layout_profiles
            .iter()
            .map(|profile| (profile.id.clone(), profile.name.clone()))
            .collect();
        let names = |first: &str| -> Vec<String> {
            std::iter::once(first.to_string()).chain(profiles.iter().map(|(_, name)| name.clone())).collect()
        };

        text(ui, theme, 12.5, language.t("Gespeicherte Profile"));
        // Eintrag 0 ist die eigene Anordnung; sie hat keine Kennung.
        let options = names(language.t("Aktuelles Dashboard"));
        if let Some(index) = select(ui, theme, "profil", Some(0), "", &options)
            && index > 0
        {
            scene.app.apply_layout_profile(&profiles[index - 1].0);
        }
        ui.add_space(10.0);
        let hint = language.t("Name für dieses Layout");
        ui.add(text_field(theme, &mut scene.app.view.profile_name, hint, 32));
        if button(ui, theme, language.t("Profil speichern")).clicked() {
            scene.app.save_layout_profile();
        }

        ui.add_space(14.0);
        text(ui, theme, 12.5, language.t("Profil im Spielmodus"));
        let chosen = scene.app.preferences.game_layout_profile.as_deref();
        let current = profiles.iter().position(|(id, _)| Some(id.as_str()) == chosen).map_or(0, |index| index + 1);
        let options = names(language.t("Aktuelles Dashboard behalten"));
        if let Some(index) = select(ui, theme, "spielprofil", Some(current), "", &options) {
            scene.app.preferences.game_layout_profile = (index > 0).then(|| profiles[index - 1].0.clone());
            scene.app.settings_changed();
        }
        let hint = "Wähle ein gespeichertes Kartenprofil, das Engine Room bei einem erkannten Spiel zeigt.";
        muted(ui, theme, 11.5, language.t(hint));
    });
}
