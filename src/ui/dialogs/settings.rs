//! Einstellungen in acht Gruppen.

use egui::{Align, Color32, Layout, ScrollArea, Sense, Stroke, StrokeKind, Ui, vec2};

use super::{Side, list_row, section, two_line_height, window, window_header};
use crate::app::{Dashboard, Dialog, SettingsTab};
use crate::model::cards::Card;
use crate::model::format::web_url;
use crate::model::settings::{
    BrowserShortcut, DEFAULT_FONT_SIZE, MAX_BROWSER_SHORTCUTS, MAX_FONT_SIZE, MAX_QUICK_APP_FAVORITES,
    MAX_REFRESH_SECONDS, MIN_FONT_SIZE, MIN_REFRESH_SECONDS,
};
use crate::model::warnings::DEFINITIONS;
use crate::platform::shell;
use crate::services::spotify::REDIRECT_URI;
use crate::services::web;
use crate::ui::Scene;
use crate::ui::theme::{COLOR_PROFILES, FONTS, Theme, color_text, profile_index};
use crate::ui::widgets::{
    IconShape, button, checkbox, eyebrow, icon, icon_button, message, muted, one_line, select, separator, slider,
    split_row, strong, switch, text, text_field,
};

const TABS: [(SettingsTab, &str, &str, &str); 8] = [
    (SettingsTab::General, icon::SETTINGS, "Allgemein", "Sprache & Anzeige"),
    (SettingsTab::Appearance, icon::STYLE, "Darstellung", "Design & Schrift"),
    (SettingsTab::Cards, icon::GRID, "Dashboard", "Karten & Inhalte"),
    (SettingsTab::Quick, icon::LIGHTNING, "Schnellzugriff", "Web & Wetter"),
    (SettingsTab::Warnings, icon::WARNING, "Warnungen", "Grenzwerte"),
    (SettingsTab::Performance, icon::TASK_MANAGER, "Leistung", "Messung & Spielmodus"),
    (SettingsTab::Connections, icon::LINK, "Verbindungen", "Spotify & Datenschutz"),
    (SettingsTab::Updates, icon::UPDATE, "Updates", "Version & Wartung"),
];

pub fn show(ui: &mut Ui, scene: &mut Scene, tab: SettingsTab) {
    window(ui, scene, "einstellungen", Side::Center, vec2(1040.0, 820.0), |ui, scene| {
        let (theme, language) = (scene.theme, scene.text);
        window_header(ui, scene, language.t("Anpassung"), language.t("Einstellungen"));
        muted(ui, theme, 12.0, language.t("Passe Engine Room an. Änderungen werden sofort gespeichert."));
        ui.add_space(6.0);
        let content_height = (ui.available_height() - startup_height(theme) - 44.0).max(100.0);
        ui.horizontal_top(|ui| {
            ui.allocate_ui_with_layout(vec2(theme.scaled(210.0), content_height), Layout::top_down(Align::Min), |ui| {
                ScrollArea::vertical().id_salt("gruppen").show(ui, |ui| navigation(ui, scene, tab));
            });
            ui.add_space(8.0);
            let size = vec2(ui.available_width(), content_height);
            ui.allocate_ui_with_layout(size, Layout::top_down(Align::Min), |ui| {
                ScrollArea::vertical().id_salt(format!("{tab:?}")).auto_shrink(false).show(ui, |ui| {
                    ui.set_max_width(ui.available_width() - 12.0);
                    match tab {
                        SettingsTab::General => general(ui, scene),
                        SettingsTab::Appearance => appearance(ui, scene),
                        SettingsTab::Cards => cards(ui, scene),
                        SettingsTab::Quick => quick_access(ui, scene),
                        SettingsTab::Warnings => warnings(ui, scene),
                        SettingsTab::Performance => performance(ui, scene),
                        SettingsTab::Connections => connections(ui, scene),
                        SettingsTab::Updates => updates(ui, scene),
                    }
                });
            });
        });
        ui.add_space(6.0);
        startup(ui, scene);
    });
}

fn navigation(ui: &mut Ui, scene: &mut Scene, current: SettingsTab) {
    let (theme, language) = (scene.theme, scene.text);
    ui.spacing_mut().item_spacing.y = 4.0;
    for (tab, symbol, name, detail) in TABS {
        let row = list_row(ui, theme, two_line_height(theme, 12.5, 10.5, 50.0), tab == current, |ui| {
            ui.label(egui::RichText::new(symbol).font(theme.icon(theme.scaled(15.0))).color(theme.text));
            ui.add_space(2.0);
            ui.with_layout(Layout::top_down(Align::Min), |ui| {
                ui.spacing_mut().item_spacing.y = 0.0;
                ui.add_space(4.0);
                strong(ui, theme, 12.5, language.t(name));
                one_line(ui, theme.regular(10.5), theme.muted, language.t(detail));
            });
        });
        if row.clicked() {
            scene.app.open(Dialog::Settings(tab));
        }
    }
}

/// Höhe des Textes in [`startup`].
fn startup_height(theme: &Theme) -> f32 {
    (theme.line(13.0) + theme.line(11.0)).max(32.0)
}

/// "Mit Windows starten" am unteren Rand.
fn startup(ui: &mut Ui, scene: &mut Scene) {
    let (theme, language) = (scene.theme, scene.text);
    let mut toggled = false;
    section(ui, theme, |ui| {
        split_row(
            ui,
            startup_height(theme),
            |ui| {
                ui.with_layout(Layout::top_down(Align::Min), |ui| {
                    ui.spacing_mut().item_spacing.y = 0.0;
                    strong(ui, theme, 13.0, language.t("Mit Windows starten"));
                    match &scene.app.view.autostart_message {
                        Some(error) => drop(one_line(ui, theme.regular(11.0), theme.error, error)),
                        None => {
                            drop(muted(ui, theme, 11.0, language.t("Engine Room beim Anmelden automatisch öffnen")))
                        }
                    }
                });
            },
            |ui| toggled = switch(ui, theme, scene.app.view.autostart).clicked(),
        );
    });
    if toggled {
        scene.app.set_autostart(!scene.app.view.autostart);
    }
}

fn heading(ui: &mut Ui, scene: &Scene, label: &str) {
    strong(ui, scene.theme, 16.0, scene.text.t(label));
    ui.add_space(4.0);
}

/// Beschriftung, Auswahlliste und Hinweis; liefert den neuen Eintrag.
fn choice(ui: &mut Ui, scene: &Scene, label: &str, current: usize, options: &[String], hint: &str) -> Option<usize> {
    text(ui, scene.theme, 12.5, scene.text.t(label));
    let chosen = select(ui, scene.theme, label, Some(current), "", options);
    if !hint.is_empty() {
        muted(ui, scene.theme, 11.5, scene.text.t(hint));
    }
    chosen
}

/// Kontrollkästchen mit Hinweis; ruft `change` beim Umschalten auf.
fn option(
    ui: &mut Ui,
    scene: &mut Scene,
    checked: bool,
    label: &str,
    hint: &str,
    change: impl FnOnce(&mut Dashboard, bool),
) {
    let changed = checkbox(ui, scene.theme, checked, scene.text.t(label));
    if !hint.is_empty() {
        muted(ui, scene.theme, 11.5, scene.text.t(hint));
    }
    if let Some(value) = changed {
        change(scene.app, value);
        scene.app.settings_changed();
    }
}

fn general(ui: &mut Ui, scene: &mut Scene) {
    let (theme, language) = (scene.theme, scene.text);
    heading(ui, scene, "System & Allgemein");
    section(ui, theme, |ui| {
        let options = ["Deutsch".to_string(), "English".to_string()];
        let current = usize::from(scene.app.preferences.is_english());
        if let Some(index) = choice(ui, scene, "Sprache", current, &options, "") {
            scene.app.preferences.language = Some(if index == 1 { "en" } else { "de" }.into());
            scene.app.settings_changed();
        }
    });
    section(ui, theme, |ui| {
        let options = [language.t("Hamburgermenü").to_string(), language.t("Klassische Kopfleiste").to_string()];
        let hint = "Die klassische Kopfleiste zeigt Einstellungen und weitere Aktionen neben der Fenstersteuerung.";
        let current = usize::from(scene.app.preferences.uses_classic_menu());
        if let Some(index) = choice(ui, scene, "Menü", current, &options, hint) {
            scene.app.preferences.right_menu_style = Some(if index == 1 { "classic" } else { "hamburger" }.into());
            scene.app.settings_changed();
        }
    });
    section(ui, theme, |ui| gpu_choice(ui, scene));
    section(ui, theme, |ui| display_choice(ui, scene));
    section(ui, theme, |ui| {
        let checked = scene.app.preferences.spotify_artwork_lookup == Some(true);
        let hint = "Wenn aktiviert, wird der aktuelle Titel an Apple iTunes gesendet, um ein Cover zu finden. Standardmäßig aus.";
        option(ui, scene, checked, "Spotify-Cover online suchen", hint, |app, value| {
            app.preferences.spotify_artwork_lookup = Some(value);
        });
    });
    section(ui, theme, |ui| {
        let checked = scene.app.preferences.desktop_shortcut == Some(true);
        option(ui, scene, checked, "Desktop-Verknüpfung erstellen", "", Dashboard::set_desktop_shortcut);
        if let Some(error) = &scene.app.view.shortcut_message {
            message(ui, theme, &Err(error.clone()));
        }
    });
    section(ui, theme, |ui| {
        strong(ui, theme, 13.5, language.t("Einstellungen sichern"));
        ui.horizontal(|ui| {
            if button(ui, theme, language.t("Exportieren")).clicked() {
                scene.app.choose_export();
            }
            if button(ui, theme, language.t("Importieren")).clicked() {
                scene.app.choose_import();
            }
        });
        if let Some(status) = &scene.app.view.transfer_message {
            message(ui, theme, status);
        }
    });
}

fn gpu_choice(ui: &mut Ui, scene: &mut Scene) {
    let language = scene.text;
    let gpus = scene.app.physical_gpus();
    let mut options: Vec<String> =
        gpus.iter().enumerate().map(|(index, gpu)| format!("{} (GPU {})", gpu.model, index + 1)).collect();
    let shown = scene.app.selected_gpus();
    let current = match shown.first() {
        _ if shown.len() > 1 => gpus.len(),
        Some(first) => gpus.iter().position(|gpu| std::ptr::eq(*gpu, *first)).unwrap_or(0),
        None => 0,
    };
    let count = gpus.len();
    if count > 1 {
        options.push(language.t("Beide Grafikkarten").to_string());
    } else if count == 0 {
        let state =
            if scene.app.data.measured { "Keine Grafikkarte erkannt" } else { "Grafikkarten werden erkannt …" };
        options.push(language.t(state).to_string());
    }
    let hint = "Bei „Beide“ zeigt die Grafik-Karte zwei GPUs nebeneinander.";
    if let Some(index) = choice(ui, scene, "Angezeigte Grafikkarte", current, &options, hint) {
        scene.app.preferences.gpu_display_mode =
            Some(if index == count { "both".into() } else { format!("gpu-{index}") });
        scene.app.settings_changed();
    }
}

fn display_choice(ui: &mut Ui, scene: &mut Scene) {
    let monitors = scene.app.view.monitors.clone();
    let chosen = scene.app.preferences.target_display.clone();
    let mut options = vec![scene.text.t("Kein fester Bildschirm").to_string()];
    options.extend(monitors.iter().map(|monitor| monitor.title()));
    let mut current = 0;
    if let Some(target) = &chosen {
        current = monitors.iter().position(|monitor| monitor.matches(target)).map_or(options.len(), |index| index + 1);
        if current == options.len() {
            let name = format!("{} ({}×{})", target.label, target.width, target.height);
            options.push(scene.text.f("{} (nicht angeschlossen)", &[&name]));
        }
    }
    let hint = "Engine Room liegt dort im Vollbild und verschwindet in den Infobereich, solange der Bildschirm fehlt.";
    if let Some(index) = choice(ui, scene, "Immer im Vollbild auf", current, &options, hint) {
        if index == 0 {
            scene.app.set_target_display(None);
        } else if let Some(monitor) = monitors.get(index - 1) {
            scene.app.set_target_display(Some(monitor.describe()));
        }
    }
}

fn appearance(ui: &mut Ui, scene: &mut Scene) {
    let (theme, language) = (scene.theme, scene.text);
    heading(ui, scene, "Darstellung & Farbprofile");
    section(ui, theme, |ui| profile_picker(ui, scene));
    section(ui, theme, |ui| {
        let options = [language.t("Dunkel").to_string(), language.t("Hell").to_string()];
        let current = usize::from(scene.app.preferences.is_light());
        if let Some(index) = choice(ui, scene, "Hell-/Dunkelmodus", current, &options, "") {
            scene.app.preferences.appearance_mode = Some(if index == 1 { "light" } else { "dark" }.into());
            scene.app.settings_changed();
        }
        let options = ["Classic · Original".to_string(), "Glass · Frost".to_string()];
        let current = usize::from(scene.app.preferences.is_glass());
        if let Some(index) = choice(ui, scene, "Designsystem", current, &options, "") {
            scene.app.preferences.design_system = Some(if index == 1 { "glass" } else { "classic" }.into());
            scene.app.settings_changed();
        }
    });
    section(ui, theme, |ui| {
        if button(ui, theme, language.t("Karten verschieben")).clicked() {
            scene.app.start_arranging();
        }
        let hint = "Im Modus erscheint auf jeder Karte ein klarer Ziehgriff. Ziehe Karten an ihre neue Position oder blende sie direkt aus.";
        muted(ui, theme, 11.5, language.t(hint));
    });
    section(ui, theme, |ui| {
        let options = FONTS.map(|(name, ..)| name.to_string());
        let current = options.iter().position(|name| name == scene.app.preferences.font_name()).unwrap_or(0);
        if let Some(index) = choice(ui, scene, "Schriftart", current, &options, "") {
            scene.app.preferences.font = Some(options[index].clone());
            scene.app.settings_changed();
        }
        ui.add_space(6.0);
        let mut size = scene.app.preferences.font_size() as f32;
        text(ui, theme, 12.5, &format!("{}  {size:.0} px", language.t("Schriftgröße")));
        // Erst beim Loslassen übernehmen, sonst wandert der Regler mit.
        let id = ui.id().with("schriftgroesse");
        size = ui.data(|data| data.get_temp(id)).unwrap_or(size);
        let response = slider(ui, theme, &mut size, MIN_FONT_SIZE as f32..=MAX_FONT_SIZE as f32, true);
        if response.dragged() {
            ui.data_mut(|data| data.insert_temp(id, size));
        } else if response.drag_stopped() || response.changed() {
            ui.data_mut(|data| data.remove::<f32>(id));
            scene.app.preferences.font_size = Some(size as u32).filter(|&size| size != DEFAULT_FONT_SIZE);
            scene.app.settings_changed();
        }
    });
    section(ui, theme, |ui| custom_colors(ui, scene));
    section(ui, theme, |ui| {
        strong(ui, theme, 13.5, language.t("Hilfe"));
        if button(ui, theme, language.t("Tutorial erneut starten")).clicked() {
            scene.app.start_tutorial();
        }
    });
}

fn profile_picker(ui: &mut Ui, scene: &mut Scene) {
    let (theme, language) = (scene.theme, scene.text);
    let current = profile_index(scene.app.preferences.theme.as_deref());
    let count = COLOR_PROFILES.len();
    let mut chosen = None;
    ui.horizontal(|ui| {
        if icon_button(ui, theme, icon::BACK, 34.0, IconShape::Square, language.t("Vorheriges Farbprofil")).clicked() {
            chosen = Some((current + count - 1) % count);
        }
        let width = ui.available_width() - 42.0;
        ui.allocate_ui_with_layout(vec2(width, 40.0), Layout::top_down(Align::Center), |ui| {
            ui.spacing_mut().item_spacing.y = 1.0;
            eyebrow(ui, theme, language.t("Farbprofil"));
            strong(ui, theme, 16.0, language.t(COLOR_PROFILES[current].name));
        });
        if icon_button(ui, theme, icon::FORWARD, 34.0, IconShape::Square, language.t("Nächstes Farbprofil")).clicked()
        {
            chosen = Some((current + 1) % count);
        }
    });
    // Farben des Profils, darunter alle Profile zum direkten Anklicken.
    let (area, _) = ui.allocate_exact_size(vec2(ui.available_width(), 30.0), Sense::hover());
    let width = area.width() / 6.0;
    for (index, value) in COLOR_PROFILES[current].colors.into_iter().enumerate() {
        let min = area.min + vec2(index as f32 * width, 0.0);
        let swatch = egui::Rect::from_min_size(min, vec2(width - 5.0, area.height()));
        ui.painter().rect(swatch, 7, crate::ui::theme::color(value), theme.border_stroke(), StrokeKind::Inside);
    }
    ui.add_space(4.0);
    ui.horizontal_wrapped(|ui| {
        for (index, profile) in COLOR_PROFILES.iter().enumerate() {
            let (area, response) = ui.allocate_exact_size(vec2(30.0, 30.0), Sense::click());
            ui.painter().circle_filled(area.center(), 12.0, crate::ui::theme::color(profile.colors[1]));
            ui.painter().circle_filled(area.center(), 6.5, crate::ui::theme::color(profile.colors[2]));
            let stroke = if index == current { Stroke::new(2.0_f32, theme.text) } else { theme.border_stroke() };
            ui.painter().circle_stroke(area.center(), 13.0, stroke);
            if response.on_hover_text(language.t(profile.name)).clicked() {
                chosen = Some(index);
            }
        }
    });
    let hint = "Das Profil stimmt Hintergrund, Karten, Akzentfarben und Dashboard-Details gemeinsam ab.";
    muted(ui, theme, 11.5, language.t(hint));
    if let Some(index) = chosen {
        let preferences = &mut scene.app.preferences;
        preferences.theme = Some(COLOR_PROFILES[index].id.into());
        // Eigene Farben würden das neue Profil verdecken.
        preferences.custom_accent_color = None;
        preferences.custom_background_color = None;
        scene.app.settings_changed();
    }
}

fn custom_colors(ui: &mut Ui, scene: &mut Scene) {
    let (theme, language) = (scene.theme, scene.text);
    strong(ui, theme, 13.5, language.t("Eigene Farben & Hintergrund"));
    let mut changed = false;
    let preferences = &mut scene.app.preferences;
    for (label, setting, shown) in [
        ("Akzentfarbe", &mut preferences.custom_accent_color, theme.accent),
        ("Hintergrundfarbe", &mut preferences.custom_background_color, theme.background),
    ] {
        split_row(
            ui,
            theme.button_height().max(32.0),
            |ui| drop(text(ui, theme, 12.5, language.t(label))),
            |ui| {
                if setting.is_some() && button(ui, theme, language.t("Zurücksetzen")).clicked() {
                    *setting = None;
                    changed = true;
                }
                let mut value: Color32 = shown;
                if ui.color_edit_button_srgba(&mut value).changed() {
                    *setting = Some(color_text(value));
                    changed = true;
                }
            },
        );
    }
    text(ui, theme, 12.5, language.t("Eigenes Hintergrundbild"));
    ui.horizontal(|ui| {
        if button(ui, theme, language.t("Bild auswählen …")).clicked() {
            scene.app.choose_background_image();
        }
        if scene.app.preferences.custom_background_image.is_some()
            && button(ui, theme, language.t("Bild entfernen")).clicked()
        {
            scene.app.preferences.custom_background_image = None;
            changed = true;
        }
    });
    if let Some(error) = &scene.app.view.background_message {
        message(ui, theme, &Err(error.clone()));
    }
    if changed {
        scene.app.settings_changed();
    }
}

fn cards(ui: &mut Ui, scene: &mut Scene) {
    let (theme, language) = (scene.theme, scene.text);
    heading(ui, scene, "Dashboard-Karten");
    let hint = "Öffne eine Karte über den Pfeil, um ihre Inhalte einzeln ein- oder auszublenden.";
    muted(ui, theme, 12.0, language.t(hint));
    ui.columns(2, |columns| {
        for (index, card) in Card::ALL.into_iter().enumerate() {
            let ui = &mut columns[index % 2];
            section(ui, theme, |ui| card_options(ui, scene, card));
        }
    });
    section(ui, theme, |ui| {
        let checked = scene.app.preferences.has_smooth_bars();
        let hint = "CPU, Arbeitsspeicher und Grafik gleiten zum neuen Messwert. Im Spielmodus ruht die Bewegung.";
        option(ui, scene, checked, "Balken sanft bewegen", hint, Dashboard::set_smooth_bars);
    });
    section(ui, theme, |ui| {
        let checked = !scene.app.preferences.footer_hidden;
        let hint = "Die Zeile ganz unten mit dem Hinweis auf das Original und dessen Links.";
        option(ui, scene, checked, "Fußzeile anzeigen", hint, Dashboard::set_footer_visible);
    });
}

fn card_options(ui: &mut Ui, scene: &mut Scene, card: Card) {
    let (theme, language) = (scene.theme, scene.text);
    let id = egui::Id::new(("karte-offen", card.key()));
    let mut open: bool = ui.data(|data| data.get_temp(id)).unwrap_or(false);
    let hidden = scene.app.preferences.is_card_hidden(card.key());
    let mut visible = None;
    split_row(
        ui,
        26.0,
        |ui| visible = checkbox(ui, theme, !hidden, language.t(card.title())),
        |ui| {
            let symbol = if open { icon::UP } else { icon::DOWN };
            if icon_button(ui, theme, symbol, 24.0, IconShape::Plain, language.t("Inhalte anzeigen")).clicked() {
                open = !open;
            }
        },
    );
    ui.data_mut(|data| data.insert_temp(id, open));
    if let Some(visible) = visible {
        let hidden_cards = &mut scene.app.preferences.hidden_cards;
        hidden_cards.retain(|key| key != card.key());
        if !visible {
            hidden_cards.push(card.key().into());
        }
        scene.app.settings_changed();
    }
    if open {
        ui.indent(id, |ui| {
            for &(element, label) in card.elements() {
                let shown = scene.app.preferences.is_element_visible(element);
                if let Some(value) = checkbox(ui, theme, shown, language.t(label)) {
                    scene.app.preferences.card_elements.insert(element.into(), value);
                    scene.app.settings_changed();
                }
            }
        });
    }
}

fn quick_access(ui: &mut Ui, scene: &mut Scene) {
    let theme = scene.theme;
    heading(ui, scene, "Schnellzugriff & Wetter");
    section(ui, theme, |ui| shortcut_settings(ui, scene));
    section(ui, theme, |ui| quick_app_settings(ui, scene));
    section(ui, theme, |ui| {
        let language = scene.text;
        text(ui, theme, 12.5, language.t("Wetter-Ort"));
        let mut save = false;
        ui.horizontal(|ui| {
            let width = ui.available_width() - theme.scaled(120.0);
            let hint = language.t("Stadt, z. B. Berlin");
            let field = ui.add_sized(
                [width, theme.field_height()],
                text_field(theme, &mut scene.app.view.weather_input, hint, 80),
            );
            if std::mem::take(&mut scene.app.view.jump_to_weather_input) {
                field.request_focus();
                field.scroll_to_me(Some(Align::Center));
            }
            save = field.lost_focus() && ui.input(|input| input.key_pressed(egui::Key::Enter));
            save |= button(ui, theme, language.t("Speichern")).clicked();
        });
        if save {
            scene.app.save_weather_city();
        }
        let hint = "Der eingegebene Ort wird für Wetterdaten an Open-Meteo gesendet. Es findet keine automatische Standortbestimmung statt.";
        muted(ui, theme, 11.5, scene.app.view.weather_message.as_deref().unwrap_or(language.t(hint)));
    });
}

fn shortcut_settings(ui: &mut Ui, scene: &mut Scene) {
    let (theme, language) = (scene.theme, scene.text);
    let mut changed = false;
    let shortcuts = &mut scene.app.preferences.browser_shortcuts;
    split_row(
        ui,
        theme.button_height(),
        |ui| drop(strong(ui, theme, 13.5, language.t("Browser-Shortcuts"))),
        |ui| {
            let has_room = shortcuts.len() < MAX_BROWSER_SHORTCUTS;
            if ui.add_enabled_ui(has_room, |ui| button(ui, theme, language.t("+ Hinzufügen")).clicked()).inner {
                shortcuts.push(BrowserShortcut::default());
                changed = true;
            }
        },
    );
    let hint = "Eigene Webseiten als Schnellzugriff auf dem Dashboard. Es sind bis zu 6 Shortcuts möglich.";
    muted(ui, theme, 11.5, language.t(hint));
    let mut removed = None;
    for (index, shortcut) in shortcuts.iter_mut().enumerate() {
        ui.push_id(index, |ui| {
            ui.horizontal(|ui| {
                let width = ui.available_width() - 48.0;
                let name = text_field(theme, &mut shortcut.title, language.t("Name"), 32);
                changed |= ui.add_sized([width * 0.35, theme.field_height()], name).changed();
                let address = text_field(theme, &mut shortcut.url, "https://…", 2048);
                changed |= ui.add_sized([width * 0.65 - 8.0, theme.field_height()], address).changed();
                let hint = language.t("Shortcut entfernen");
                if icon_button(ui, theme, icon::CLOSE, 32.0, IconShape::Plain, hint).clicked() {
                    removed = Some(index);
                }
            });
            if !shortcut.url.trim().is_empty() && web_url(&shortcut.url).is_none() {
                let error = language.t("Bitte eine gültige HTTP- oder HTTPS-Adresse angeben.");
                message(ui, theme, &Err(error.into()));
            }
        });
    }
    if let Some(index) = removed {
        shortcuts.remove(index);
        changed = true;
    }
    if changed {
        scene.app.settings_changed();
    }
}

fn quick_app_settings(ui: &mut Ui, scene: &mut Scene) {
    const MAX_LISTED: usize = 250;
    let (theme, language) = (scene.theme, scene.text);
    let mut rescan = false;
    split_row(
        ui,
        theme.button_height(),
        |ui| drop(strong(ui, theme, 13.5, language.t("App-Favoriten"))),
        |ui| rescan = button(ui, theme, language.t("Apps suchen")).clicked(),
    );
    if rescan {
        scene.app.rescan_start_menu();
    }
    muted(ui, theme, 11.5, language.t("Bis zu sechs Apps vom PC als Dashboard-Kacheln speichern."));
    if scene.app.data.scanning || scene.app.data.start_menu.is_none() {
        muted(ui, theme, 12.0, language.t("Startmenü wird geladen …"));
        return;
    }
    let favorites = scene.app.preferences.quick_app_favorites.clone();
    let is_full = favorites.len() >= MAX_QUICK_APP_FAVORITES;
    ui.add(text_field(theme, &mut scene.app.view.search, language.t("Liste filtern …"), 80));
    let query = scene.app.view.search.trim().to_lowercase();
    // Gewählte zuerst, damit man sie wiederfindet.
    let mut apps: Vec<(String, String, bool)> = scene
        .app
        .launch_items()
        .iter()
        .filter(|item| item.name.to_lowercase().contains(&query))
        .map(|item| (item.id.clone(), item.name.clone(), favorites.contains(&item.id)))
        .collect();
    apps.sort_by_key(|(.., chosen)| !chosen);
    apps.truncate(MAX_LISTED);
    let mut toggled = None;
    let list = egui::ScrollArea::vertical().id_salt("app-favoriten").max_height(theme.scaled(240.0));
    list.show(ui, |ui| {
        ui.columns(2, |columns| {
            for (index, (id, name, chosen)) in apps.iter().enumerate() {
                columns[index % 2].add_enabled_ui(*chosen || !is_full, |ui| {
                    if checkbox(ui, theme, *chosen, name).is_some() {
                        toggled = Some(id.clone());
                    }
                });
            }
        });
    });
    if let Some(id) = toggled {
        scene.app.toggle_quick_app(&id);
    }
}

fn warnings(ui: &mut Ui, scene: &mut Scene) {
    let (theme, language) = (scene.theme, scene.text);
    heading(ui, scene, "Systemwarnungen");
    let hint = "Aktiviere einzelne Warnungen und lege fest, ab welchem Wert sie im Dashboard erscheinen. Ein Hinweis bleibt sichtbar, bis der Messwert wieder unter den Grenzwert fällt.";
    muted(ui, theme, 12.0, language.t(hint));
    ui.add_space(4.0);
    let mut changed = false;
    section(ui, theme, |ui| {
        for (index, definition) in DEFINITIONS.iter().enumerate() {
            if index > 0 {
                separator(ui, theme);
            }
            let settings = &mut scene.app.preferences.system_warnings;
            let enabled = definition.is_enabled(settings);
            let mut threshold = definition.threshold(settings) as f32;
            let before = threshold;
            let mut toggled = None;
            ui.horizontal(|ui| {
                let label_size = vec2(theme.scaled(280.0), theme.scaled(40.0));
                ui.set_height(label_size.y + 4.0);
                ui.allocate_ui_with_layout(label_size, Layout::top_down(Align::Min), |ui| {
                    ui.set_width(label_size.x);
                    ui.spacing_mut().item_spacing.y = 0.0;
                    toggled = checkbox(ui, theme, enabled, language.t(definition.label));
                    muted(ui, theme, 11.0, language.t(definition.description));
                });
                let width = (ui.available_width() - theme.scaled(70.0)).max(60.0);
                let range = definition.min_threshold as f32..=definition.max_threshold as f32;
                ui.allocate_ui(vec2(width, 24.0), |ui| slider(ui, theme, &mut threshold, range, enabled));
                strong(ui, theme, 13.0, &format!("{threshold:.0} {}", definition.unit));
            });
            if toggled.is_some() || threshold != before {
                let setting = settings.entry(definition.id.into()).or_default();
                setting.enabled = toggled.or(setting.enabled);
                setting.threshold = Some(f64::from(threshold));
                changed = true;
            }
        }
    });
    let hint = "Nicht verfügbare Sensorwerte, etwa GPU-Temperatur oder VRAM, werden automatisch übersprungen.";
    muted(ui, theme, 11.5, language.t(hint));
    if changed {
        scene.app.settings_changed();
    }
}

fn performance(ui: &mut Ui, scene: &mut Scene) {
    let (theme, language) = (scene.theme, scene.text);
    heading(ui, scene, "Leistung & Messung");
    section(ui, theme, |ui| {
        let checked = scene.app.preferences.game_mode_enabled != Some(false);
        let hint = "Erkennt ein Spiel im Vordergrund, misst dann seltener und gibt dem Spiel Vorrang.";
        option(ui, scene, checked, "Automatischen Spielmodus aktivieren", hint, |app, value| {
            app.preferences.game_mode_enabled = Some(value);
            app.preferences.game_mode_override = None;
        });
    });
    section(ui, theme, |ui| {
        let mut seconds = scene.app.preferences.refresh_seconds() as f32;
        let label = language.f("{} Sek.", &[&seconds]);
        text(ui, theme, 12.5, &format!("{}  {label}", language.t("Sensor-Aktualisierung")));
        let range = MIN_REFRESH_SECONDS as f32..=MAX_REFRESH_SECONDS as f32;
        if slider(ui, theme, &mut seconds, range, true).changed() {
            scene.app.preferences.sensor_refresh_seconds = Some(seconds as u32);
            scene.app.settings_changed();
        }
        let hint = "Aktualisiert CPU, GPU, RAM, Netzwerk und Systemdaten im gewählten Abstand. Bei erkanntem Spiel wird höchstens alle 5 Sekunden gemessen.";
        muted(ui, theme, 11.5, language.t(hint));
    });
}

fn connections(ui: &mut Ui, scene: &mut Scene) {
    let (theme, language) = (scene.theme, scene.text);
    heading(ui, scene, "Verbindungen & Datenschutz");
    section(ui, theme, |ui| spotify_settings(ui, scene));
    section(ui, theme, |ui| {
        strong(ui, theme, 13.5, language.t("Datenschutz & Netzwerk"));
        let note = "Systemwerte, Gerätename und Zwischenablage verlassen diesen PC nicht. Die Einstellungen liegen lesbar in deinem Benutzerordner; Spotify-Anmeldung, KI-Schlüssel und Chats werden mit dem Schutz deines Windows-Benutzerkontos verschlüsselt. Engine Room fragt Updates bei GitHub ab und misst den Ping über Cloudflare. Symbole deiner Browser-Shortcuts werden von den jeweiligen Webseiten geladen. Wenn du einen Wetter-Ort einträgst, wird er an Open-Meteo gesendet. SideBrows überträgt Suchanfragen und besuchte Seiten an Google bzw. die jeweiligen Webseiten. Spotify-Titel werden nur bei aktivierter Cover-Suche an Apple iTunes gesendet. SideBot schickt deine Nachrichten und zusammengefasste Messwerte an den gewählten KI-Anbieter.";
        muted(ui, theme, 12.0, language.t(note));
    });
}

fn spotify_settings(ui: &mut Ui, scene: &mut Scene) {
    let (theme, language) = (scene.theme, scene.text);
    strong(ui, theme, 13.5, language.t("Spotify-Playlist"));
    text(ui, theme, 12.5, language.t("Spotify Client-ID"));
    let hint = language.t("Client-ID aus dem Spotify Developer Dashboard");
    ui.add(text_field(theme, &mut scene.app.spotify.client_id_input, hint, 128));
    let note = "Lege im Spotify Developer Dashboard eine App an und registriere diese Redirect-URI:";
    muted(ui, theme, 11.5, language.t(note));
    ui.horizontal(|ui| {
        strong(ui, theme, 12.0, REDIRECT_URI);
        if button(ui, theme, language.t("Kopieren")).clicked() {
            scene.app.backend.command(crate::app::backend::Command::CopyText(REDIRECT_URI.into()));
        }
        if ui.link(egui::RichText::new("Spotify Developer Dashboard ↗").font(theme.regular(12.0))).clicked() {
            let _ = shell::open_web("https://developer.spotify.com/dashboard");
        }
    });
    let note = "Danach verbindest du dein Spotify-Konto. Das Zugriffstoken wird lokal verschlüsselt gespeichert. Das Entwicklerkonto benötigt Premium. Angezeigt werden nur Playlists, die du bearbeiten kannst.";
    muted(ui, theme, 11.5, language.t(note));
    let status = scene.app.spotify.status.clone();
    ui.horizontal(|ui| {
        let can_connect = !scene.app.spotify.busy && !scene.app.spotify.client_id_input.trim().is_empty();
        let label = if status.connected { "Erneut verbinden" } else { "Mit Spotify verbinden" };
        if ui.add_enabled_ui(can_connect, |ui| button(ui, theme, language.t(label)).clicked()).inner {
            scene.app.connect_spotify();
        }
        if status.connected && button(ui, theme, language.t("Verbindung trennen")).clicked() {
            scene.app.disconnect_spotify();
        }
    });
    text(ui, theme, 12.5, language.t("Ziel-Playlist"));
    let names: Vec<String> = scene.app.spotify.playlists.iter().map(|playlist| playlist.name.clone()).collect();
    let chosen = scene.app.preferences.spotify_playlist_id.as_deref();
    let current = scene.app.spotify.playlists.iter().position(|playlist| Some(playlist.id.as_str()) == chosen);
    let placeholder = if status.connected { "Playlist auswählen" } else { "Erst Spotify verbinden" };
    ui.add_enabled_ui(status.connected, |ui| {
        if let Some(index) = select(ui, theme, "playlist", current, language.t(placeholder), &names) {
            scene.app.preferences.spotify_playlist_id = Some(scene.app.spotify.playlists[index].id.clone());
            scene.app.settings_changed();
        }
    });
    let fallback = if status.needs_renewal {
        "Bitte Spotify erneut verbinden, um die Berechtigungen zu aktualisieren."
    } else if status.connected {
        "Mit Spotify verbunden."
    } else {
        "Noch nicht verbunden."
    };
    match &scene.app.spotify.settings_message {
        Some(status) => message(ui, theme, status),
        None => message(ui, theme, &Ok(language.t(fallback).into())),
    }
}

fn updates(ui: &mut Ui, scene: &mut Scene) {
    let (theme, language) = (scene.theme, scene.text);
    heading(ui, scene, "Updates & Wartung");
    section(ui, theme, |ui| {
        strong(ui, theme, 13.5, &format!("Engine Room {}", env!("CARGO_PKG_VERSION")));
        let status = match &scene.app.data.update {
            None => Ok(language.t("Suche nach einer neuen Version …").to_string()),
            Some(Ok(Some(version))) => Ok(language.f("Engine Room {} ist verfügbar.", &[version])),
            Some(Ok(None)) => Ok(language.t("Engine Room ist aktuell.").to_string()),
            Some(Err(_)) => Err(language.t("Update-Prüfung derzeit nicht möglich.").to_string()),
        };
        message(ui, theme, &status);
        ui.horizontal(|ui| {
            if button(ui, theme, language.t("Erneut prüfen")).clicked() {
                scene.app.check_for_update();
            }
            if matches!(scene.app.data.update, Some(Ok(Some(_))))
                && button(ui, theme, language.t("Release öffnen →")).clicked()
            {
                let _ = shell::open_web(web::RELEASES_PAGE);
            }
        });
    });
    section(ui, theme, |ui| {
        strong(ui, theme, 13.5, language.t("Temporäre Dateien"));
        if button(ui, theme, language.t("Windows-Temp-Ordner öffnen")).clicked() {
            scene.app.open_temp_folder();
        }
        let hint = "Öffnet den Ordner mit temporären Dateien. Du kannst dort selbst auswählen, was du löschst.";
        muted(ui, theme, 11.5, language.t(hint));
    });
    section(ui, theme, |ui| {
        strong(ui, theme, 13.5, language.t("Zurücksetzen"));
        if scene.app.view.confirm_reset {
            let question = "Engine Room wirklich auf Standard zurücksetzen? Dashboard, Design, Warnungen und Schnellzugriffe werden zurückgesetzt. Der Autostart wird deaktiviert und die Desktopverknüpfung entfernt.";
            message(ui, theme, &Err(language.t(question).into()));
            ui.horizontal(|ui| {
                if button(ui, theme, language.t("Ja, zurücksetzen")).clicked() {
                    scene.app.reset_settings();
                }
                if button(ui, theme, language.t("Abbrechen")).clicked() {
                    scene.app.view.confirm_reset = false;
                }
            });
        } else if button(ui, theme, language.t("Alles auf Standard setzen")).clicked() {
            scene.app.view.confirm_reset = true;
            scene.app.view.maintenance_message = None;
        }
    });
    if let Some(status) = &scene.app.view.maintenance_message {
        message(ui, theme, status);
    }
}
