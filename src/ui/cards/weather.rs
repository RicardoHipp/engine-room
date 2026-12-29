//! Wetterkachel.

use egui::{Align2, Sense, StrokeKind, Ui, vec2};

use super::media::row_button;
use crate::app::{Dialog, WeatherState};
use crate::services::weather::description;
use crate::ui::Scene;
use crate::ui::widgets::{card_heading, is_link_clicked, muted, one_line, split_row, status, text};

/// Symbol zum Wettercode (Windows-Symbolschrift).
pub fn symbol(code: u32) -> &'static str {
    match description(code) {
        "Klar" => "☀",
        "Überwiegend klar" => "⛅",
        "Nieselregen" | "Regen" => "🌧",
        "Schnee" => "❄",
        "Gewitter" => "⛈",
        _ => "☁",
    }
}

pub fn show(ui: &mut Ui, scene: &mut Scene) {
    let (theme, language) = (scene.theme, scene.text);
    let bottom = ui.available_rect_before_wrap().bottom() - 2.0;
    let weather = match &scene.app.data.weather {
        WeatherState::Ready(weather) => Some(weather),
        _ => None,
    };
    let state = match &scene.app.data.weather {
        WeatherState::NoCity => language.t("Ort fehlt"),
        WeatherState::Loading => language.t("Lädt..."),
        WeatherState::Failed(_) => language.t("Fehler"),
        WeatherState::Ready(weather) => weather.city.split(',').next().unwrap_or_default(),
    };
    // Der Ort und die Hinweise auf den fehlenden führen zur Einstellung dafür.
    let mut choose_city = false;
    card_heading(ui, theme, language.t("Wetter"), |ui| choose_city = is_link_clicked(status(ui, theme, state)));
    let shows = |element| scene.app.preferences.is_element_visible(element);
    let degrees = |value: f64| format!("{value:.0}°");
    if shows("weather-main") {
        ui.horizontal(|ui| {
            let (area, _) = ui.allocate_exact_size(vec2(52.0, 52.0), Sense::hover());
            ui.painter().rect(area, 12, theme.field, theme.border_stroke(), StrokeKind::Inside);
            let icon = weather.map_or("☁", |weather| symbol(weather.code));
            let color = if theme.light { theme.accent } else { theme.glow };
            ui.painter().text(area.center(), Align2::CENTER_CENTER, icon, theme.regular(26.0), color);
            ui.vertical(|ui| {
                ui.spacing_mut().item_spacing.y = 0.0;
                let temperature = weather.map_or("--°".into(), |weather| degrees(weather.temperature));
                ui.label(egui::RichText::new(temperature).font(theme.bold(24.0)).color(theme.text));
                let city_missing = matches!(scene.app.data.weather, WeatherState::NoCity);
                let detail = match weather {
                    Some(weather) => language.t(description(weather.code)),
                    None if city_missing => language.t("Ort in den Einstellungen festlegen"),
                    None => "",
                };
                let detail = one_line(ui, theme.regular(11.5), theme.muted, detail);
                choose_city |= city_missing && is_link_clicked(detail);
            });
        });
    }
    if shows("weather-city") {
        let city = match &scene.app.data.weather {
            WeatherState::Ready(weather) => weather.city.as_str(),
            WeatherState::Failed(message) => message,
            WeatherState::Loading => language.t("Lädt..."),
            WeatherState::NoCity => language.t("Wetter wird nicht abgerufen"),
        };
        one_line(ui, theme.regular(11.5), theme.text, city);
    }
    if shows("weather-details") {
        let today = weather.and_then(|weather| weather.days.first());
        let (high, low) = today.map_or(("--°".into(), "--°".into()), |day| (degrees(day.high), degrees(day.low)));
        let wind = weather.map_or("--".into(), |weather| format!("{:.0}", weather.wind_speed));
        split_row(
            ui,
            18.0,
            |ui| drop(text(ui, theme, 11.5, &language.f("H: {} · T: {}", &[&high, &low]))),
            |ui| drop(muted(ui, theme, 11.5, &language.f("Wind {} km/h", &[&wind]))),
        );
    }
    let height = 32.0;
    ui.add_space((bottom - ui.cursor().top() - height).max(2.0));
    if row_button(ui, theme, "☼", language.t("Vier-Tage-Vorschau"), height).clicked() {
        scene.app.open(Dialog::Forecast);
    }
    if choose_city {
        scene.app.open_weather_settings();
    }
}
