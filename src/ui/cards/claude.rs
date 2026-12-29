//! Kachel mit den Limits des Claude-Abos.

use egui::{CursorIcon, Ui};

use crate::platform::sensors;
use crate::services::claude::{Limit, Period, Reset};
use crate::ui::Scene;
use crate::ui::header::{weekday_name, weekday_of};
use crate::ui::widgets::{
    card_heading, empty_state, is_link_clicked, meter, muted, one_line, split_row, status, strong, text,
};

pub fn show(ui: &mut Ui, scene: &mut Scene) {
    let (theme, language) = (scene.theme, scene.text);
    let claude = &scene.app.data.claude;
    let state = match claude.read_at {
        _ if claude.is_waiting => language.t("Lädt...").to_string(),
        Some(at) => language.f("Stand {}", &[&format!("{:02}:{:02}", at.hour, at.minute)]),
        None if claude.error.is_some() => language.t("Fehler").to_string(),
        None => "--".to_string(),
    };
    let mut refresh = false;
    card_heading(ui, theme, language.t("Claude-Limits"), |ui| {
        let state = status(ui, theme, &state).on_hover_text(language.t("Jetzt aktualisieren"));
        refresh = is_link_clicked(state.on_hover_cursor(CursorIcon::PointingHand));
    });
    let shown = claude.limits.iter().filter(|limit| {
        scene.app.preferences.is_element_visible(match limit.period {
            Period::FiveHours => "claude-session",
            Period::Week => "claude-week",
            Period::ModelWeek(_) => "claude-models",
        })
    });
    for limit in shown {
        limit_rows(ui, scene, limit);
    }
    if let Some(error) = claude.error {
        let message = language.t(error.message());
        if claude.limits.is_empty() {
            empty_state(ui, theme, message);
        } else {
            muted(ui, theme, 11.5, message);
        }
    }
    if refresh {
        scene.app.refresh_claude();
    }
}

fn limit_rows(ui: &mut Ui, scene: &Scene, limit: &Limit) {
    let (theme, language) = (scene.theme, scene.text);
    let name = match &limit.period {
        Period::FiveHours => language.t("5 Stunden").to_string(),
        Period::Week => language.t("Woche").to_string(),
        Period::ModelWeek(model) => language.f("Woche ({})", &[model]),
    };
    ui.add_space(2.0);
    split_row(
        ui,
        20.0,
        |ui| drop(text(ui, theme, 12.5, &name)),
        |ui| drop(strong(ui, theme, 13.0, &format!("{:.0}%", limit.used_percent))),
    );
    meter(ui, theme, limit.used_percent / 100.0);
    let reset = match limit.reset {
        Some(reset) => {
            let now = sensors::local_time();
            let time = format!("{:02}:{:02}", reset.hour, reset.minute);
            match day_of(reset, (now.year, now.month, now.day)) {
                None => language.f("Frei ab {} Uhr", &[&time]),
                Some((weekday, month, day)) => {
                    let day = format!("{}, {day}.{month}.", language.t(weekday_name(weekday)));
                    language.f("Frei ab {}, {} Uhr", &[&day, &time])
                }
            }
        }
        None => language.t("Beginnt mit der nächsten Nachricht").to_string(),
    };
    one_line(ui, theme.regular(11.5), theme.muted, &reset);
}

/// Wochentag, Monat und Tag, falls es nicht heute ist.
fn day_of(reset: Reset, today: (u16, u16, u16)) -> Option<(u16, u32, u32)> {
    let (month, day) = reset.date?;
    let year = reset.year.unwrap_or(today.0);
    if (year, month, day) == today {
        return None;
    }
    weekday_of(&format!("{year}-{month}-{day}"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_the_day_only_when_it_is_not_today() {
        let today = (2026, 12, 29);
        let reset = |date, year| Reset { date, year, hour: 2, minute: 0 };
        assert_eq!(day_of(reset(None, None), today), None);
        assert_eq!(day_of(reset(Some((12, 29)), None), today), None);
        assert_eq!(day_of(reset(Some((12, 30)), None), today), Some((3, 12, 30)));
        assert_eq!(day_of(reset(Some((1, 3)), Some(2027)), today), Some((0, 1, 3)));
    }
}
