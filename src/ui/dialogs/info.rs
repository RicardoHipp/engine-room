//! Verlaufsdiagramm, Wettervorschau und Hinweis auf neue Versionen.

use egui::epaint::PathStroke;
use egui::{Align, Align2, Layout, ScrollArea, Sense, Shape, Stroke, StrokeKind, Ui, pos2, vec2};

use super::{Side, window, window_header};
use crate::app::{HistoryKind, WeatherState};
use crate::platform::network_rights::TrafficAccess;
use crate::platform::shell;
use crate::services::weather::{Weather, description};
use crate::services::web;
use crate::ui::Scene;
use crate::ui::cards::{support_links, weather_symbol};
use crate::ui::header::{weekday_name, weekday_of};
use crate::ui::theme::mix;
use crate::ui::widgets::{button, checkbox, empty_state, message, muted, primary_button, strong, text};

pub fn history(ui: &mut Ui, scene: &mut Scene, kind: HistoryKind) {
    window(ui, scene, "verlauf", Side::Center, vec2(860.0, 440.0), |ui, scene| {
        let (theme, language) = (scene.theme, scene.text);
        let data = &scene.app.data;
        let (title, values) = match kind {
            HistoryKind::Cpu => ("CPU-Verlauf", &data.cpu_history),
            HistoryKind::Memory => ("RAM-Verlauf", &data.memory_history),
            HistoryKind::Gpu => ("GPU-Verlauf", &data.gpu_history),
        };
        let values: Vec<f32> = values.samples().collect();
        window_header(ui, scene, language.t("Letzte Messwerte"), language.t(title));
        let seconds = scene.app.preferences.refresh_seconds();
        muted(ui, theme, 12.0, &language.f("Letzte 90 Messungen · Aktualisierung alle {} Sekunden", &[&seconds]));
        ui.add_space(8.0);
        if values.is_empty() {
            empty_state(ui, theme, language.t("Noch keine Messwerte vorhanden."));
            return;
        }
        chart(ui, scene, &values);
    });
}

fn chart(ui: &mut Ui, scene: &Scene, values: &[f32]) {
    const LINES: usize = 4;
    const CAPACITY: usize = 90;
    let theme = scene.theme;
    let (area, _) = ui.allocate_exact_size(ui.available_size(), Sense::hover());
    let plot = area.with_min_x(area.left() + theme.scaled(44.0)).shrink2(vec2(0.0, 10.0));
    let highest = values.iter().copied().fold(100.0f32, f32::max);
    for line in 0..=LINES {
        let fraction = line as f32 / LINES as f32;
        let y = plot.bottom() - fraction * plot.height();
        ui.painter().hline(plot.x_range(), y, Stroke::new(1.0_f32, theme.border.gamma_multiply(0.45)));
        let label = format!("{:.0}%", highest * fraction);
        ui.painter().text(pos2(plot.left() - 8.0, y), Align2::RIGHT_CENTER, label, theme.regular(10.5), theme.muted);
    }
    // Neueste Messung rechts; anfangs bleibt links Platz.
    let step = plot.width() / (CAPACITY - 1) as f32;
    let points: Vec<_> = values
        .iter()
        .rev()
        .enumerate()
        .map(|(age, value)| pos2(plot.right() - age as f32 * step, plot.bottom() - value / highest * plot.height()))
        .collect();
    if points.len() == 1 {
        ui.painter().circle_filled(points[0], 3.0, theme.accent);
    }
    let mut fill = egui::Mesh::default();
    for point in &points {
        fill.colored_vertex(*point, theme.accent.gamma_multiply(0.35));
        fill.colored_vertex(pos2(point.x, plot.bottom()), theme.accent.gamma_multiply(0.02));
    }
    for index in 0..points.len().saturating_sub(1) as u32 {
        fill.add_triangle(2 * index, 2 * index + 1, 2 * index + 2);
        fill.add_triangle(2 * index + 1, 2 * index + 2, 2 * index + 3);
    }
    ui.painter().add(Shape::mesh(fill));
    ui.painter().add(Shape::line(points, PathStroke::new(2.0_f32, mix(theme.glow, theme.accent, 0.5))));
}

pub fn forecast(ui: &mut Ui, scene: &mut Scene) {
    window(ui, scene, "vorschau", Side::Center, vec2(820.0, 470.0), |ui, scene| {
        let (theme, language) = (scene.theme, scene.text);
        let city = match &scene.app.data.weather {
            WeatherState::Ready(weather) => weather.city.clone(),
            _ => language.t("Ort").to_string(),
        };
        let small = format!("{} · {city}", language.t("Wetter"));
        window_header(ui, scene, &small, language.t("Die nächsten vier Tage"));
        match &scene.app.data.weather {
            WeatherState::Ready(weather) => forecast_content(ui, scene, weather),
            WeatherState::Loading => empty_state(ui, theme, language.t("Lädt...")),
            WeatherState::Failed(message) => empty_state(ui, theme, message),
            WeatherState::NoCity => {
                empty_state(ui, theme, language.t("Lege zuerst in den Einstellungen einen Wetter-Ort fest."));
            }
        }
    });
}

fn forecast_content(ui: &mut Ui, scene: &Scene, weather: &Weather) {
    let (theme, language) = (scene.theme, scene.text);
    let icon_color = if theme.light { theme.accent } else { theme.glow };
    ui.columns(4, |columns| {
        for (index, (ui, day)) in columns.iter_mut().zip(&weather.days).enumerate() {
            let (area, _) = ui.allocate_exact_size(vec2(ui.available_width(), theme.scaled(178.0)), Sense::hover());
            ui.painter().rect(area, 12, theme.field, theme.border_stroke(), StrokeKind::Inside);
            let name = match weekday_of(&day.date) {
                _ if index == 0 => language.t("Heute").to_string(),
                Some((weekday, month, date)) => format!("{}, {date}.{month}.", language.t(weekday_name(weekday))),
                None => day.date.clone(),
            };
            let center = |y: f32| pos2(area.center().x, area.top() + theme.scaled(y));
            let paint = |y, content: String, font, color| {
                ui.painter().text(center(y), Align2::CENTER_CENTER, content, font, color);
            };
            paint(20.0, name, theme.bold(12.5), theme.text);
            paint(58.0, weather_symbol(day.code).into(), theme.regular(30.0), icon_color);
            paint(94.0, format!("{:.0}° / {:.0}°", day.high, day.low), theme.bold(16.0), theme.text);
            paint(122.0, language.t(description(day.code)).into(), theme.regular(11.5), theme.muted);
            let rain = format!("{:.0}", day.rain_probability);
            paint(148.0, language.f("{}% Regen", &[&rain]), theme.regular(11.5), theme.muted);
        }
    });
    ui.add_space(10.0);
    strong(ui, theme, 13.0, language.t("Stündlich heute"));
    let hours: Vec<_> = weather.hours_left_today();
    if hours.is_empty() {
        muted(ui, theme, 12.0, language.t("Stündliche Daten derzeit nicht verfügbar."));
    } else {
        ScrollArea::horizontal().id_salt("stunden").show(ui, |ui| {
            ui.horizontal(|ui| {
                for hour in hours {
                    let (area, _) =
                        ui.allocate_exact_size(vec2(theme.scaled(66.0), theme.scaled(92.0)), Sense::hover());
                    ui.painter().rect_filled(area, 10, theme.field);
                    let time = hour.time.split('T').next_back().unwrap_or_default();
                    let rain = format!("{:.0}%", hour.rain_probability);
                    for (y, content, font, color) in [
                        (14.0, time, theme.regular(11.0), theme.muted),
                        (38.0, weather_symbol(hour.code), theme.regular(18.0), icon_color),
                        (
                            60.0,
                            &hour.temperature.map_or("--°".into(), |value| format!("{value:.0}°")),
                            theme.bold(13.0),
                            theme.text,
                        ),
                        (78.0, &rain, theme.regular(10.5), theme.muted),
                    ] {
                        let position = pos2(area.center().x, area.top() + theme.scaled(y));
                        ui.painter().text(position, Align2::CENTER_CENTER, content, font, color);
                    }
                }
            });
        });
    }
    ui.with_layout(Layout::bottom_up(Align::Min), |ui| {
        let label = format!("{} ↗", language.t("Mehr Wetterdetails auf wetter.com"));
        if ui.link(egui::RichText::new(label).font(theme.regular(12.0))).clicked() {
            let city = weather.city.split(',').next().unwrap_or_default();
            if let Ok(address) = url::Url::parse_with_params("https://www.wetter.com/suche/", [("search", city)]) {
                let _ = shell::open_web(address.as_str());
            }
        }
    });
}

pub fn update(ui: &mut Ui, scene: &mut Scene) {
    window(ui, scene, "update", Side::Center, vec2(480.0, 250.0), |ui, scene| {
        let (theme, language) = (scene.theme, scene.text);
        window_header(ui, scene, language.t("Update verfügbar"), language.t("Neue Version von Engine Room"));
        let version = match &scene.app.data.update {
            Some(Ok(Some(version))) => version.clone(),
            _ => String::new(),
        };
        let copy = "Engine Room {} ist erschienen. Auf GitHub steht, was neu ist.";
        text(ui, theme, 13.0, &language.f(copy, &[&version]));
        ui.with_layout(Layout::right_to_left(Align::Max), |ui| {
            if primary_button(ui, theme, language.t("Release öffnen →")).clicked() {
                let _ = shell::open_web(web::RELEASES_PAGE);
                scene.app.view.dialog = None;
            }
            if button(ui, theme, language.t("Später")).clicked() {
                scene.app.view.dialog = None;
            }
        });
    });
}

/// Dank an das Original, sobald die Fußzeile ausgeblendet ist.
pub fn thanks(ui: &mut Ui, scene: &mut Scene) {
    window(ui, scene, "danke", Side::Center, vec2(520.0, 250.0), |ui, scene| {
        let (theme, language) = (scene.theme, scene.text);
        window_header(ui, scene, language.t("Fußzeile ausgeblendet"), language.t("Dankeschön, PilzNagel!"));
        let copy = "Engine Room ist nach dem Vorbild von Sidekick Monitor entstanden. Ohne diese Arbeit gäbe es das Programm nicht.";
        text(ui, theme, 13.0, language.t(copy));
        ui.add_space(4.0);
        ui.horizontal(|ui| {
            strong(ui, theme, 12.0, language.t("Unterstütze das Original"));
            support_links(ui, scene);
        });
        ui.add_space(4.0);
        let hint = "Wieder einblenden kannst du die Zeile in den Einstellungen unter „Dashboard“.";
        muted(ui, theme, 11.5, language.t(hint));
        ui.with_layout(Layout::right_to_left(Align::Max), |ui| {
            if primary_button(ui, theme, language.t("Original auf GitHub →")).clicked() {
                let _ = shell::open_web(web::PROJECT_PAGE);
                scene.app.view.dialog = None;
            }
            if button(ui, theme, language.t("Schließen")).clicked() {
                scene.app.view.dialog = None;
            }
        });
    });
}

/// Erklärt die Liste der Apps in der Netzwerkkarte und holt die Erlaubnis dafür.
pub fn app_traffic(ui: &mut Ui, scene: &mut Scene) {
    window(ui, scene, "verkehr", Side::Center, vec2(580.0, 340.0), |ui, scene| {
        let (theme, language) = (scene.theme, scene.text);
        window_header(ui, scene, language.t("Netzwerk"), language.t("Apps mit dem meisten Verkehr"));
        let access = scene.app.view.traffic_access;
        let paragraph = |ui: &mut Ui, copy: &str| {
            text(ui, theme, 13.0, language.t(copy));
            ui.add_space(4.0);
        };
        paragraph(ui, "Die Netzwerkkarte kann zeigen, welche drei Apps gerade am meisten übertragen.");
        match access {
            TrafficAccess::Allowed => {
                paragraph(ui, "Dein Konto hat die Erlaubnis von Windows dafür, es ist nichts weiter zu tun.");
                paragraph(ui, "↓ ist der Empfang, ↑ der Versand. Verkehr innerhalb des PCs zählt nicht mit.");
                paragraph(
                    ui,
                    "Windows meldet die Daten bis zu drei Sekunden später, deshalb hängen die Werte etwas nach.",
                );
            }
            TrafficAccess::Missing => {
                paragraph(ui, "Windows verrät das nur Konten, die dafür eine Erlaubnis haben. Deinem fehlt sie noch.");
                paragraph(ui, "1. Klicke auf „Erlaubnis geben“ und bestätige die Frage von Windows mit „Ja“.");
                paragraph(
                    ui,
                    "2. Melde dich danach einmal von Windows ab und wieder an. Das ist nur dieses eine Mal nötig.",
                );
                let details = "Dein Konto kommt dabei in die Windows-Gruppe „Leistungsprotokollbenutzer“. Programme, die du startest, dürfen dann Leistungsdaten von Windows mitlesen. Adminrechte bekommt Engine Room nicht.";
                muted(ui, theme, 11.5, language.t(details));
            }
            TrafficAccess::NeedsSignIn => {
                paragraph(
                    ui,
                    "Fast fertig: Dein Konto hat die Erlaubnis, sie gilt aber erst ab der nächsten Anmeldung.",
                );
                paragraph(ui, "Speichere offene Dateien und melde dich einmal von Windows ab und wieder an.");
            }
        }
        if let Some(error) = &scene.app.view.traffic_error {
            message(ui, theme, &Err(language.t(error).to_string()));
        }
        if access == TrafficAccess::Allowed {
            ui.add_space(4.0);
            let shown = scene.app.preferences.is_element_visible("network-apps");
            if let Some(shown) = checkbox(ui, theme, shown, language.t("Liste in der Netzwerkkarte anzeigen")) {
                scene.app.preferences.card_elements.insert("network-apps".into(), shown);
                scene.app.settings_changed();
            }
        }
        ui.with_layout(Layout::right_to_left(Align::Max), |ui| {
            if access == TrafficAccess::Missing {
                let is_waiting = scene.app.view.is_requesting_traffic;
                let label = if is_waiting { "Warte auf Windows …" } else { "Erlaubnis geben" };
                if primary_button(ui, theme, language.t(label)).clicked() && !is_waiting {
                    scene.app.request_app_traffic();
                }
            }
            if button(ui, theme, language.t("Schließen")).clicked() {
                scene.app.view.dialog = None;
            }
        });
    });
}
