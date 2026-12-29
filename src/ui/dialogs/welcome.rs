//! Ersteinrichtung und Rundgang.

use egui::{Align, Align2, Area, Color32, Frame, Id, Layout, Margin, Order, Stroke, StrokeKind, Ui, pos2, vec2};

use super::{Side, window};
use crate::app::Dialog;
use crate::ui::theme::{COLOR_PROFILES, profile_index};
use crate::ui::widgets::{button, checkbox, cover_image, eyebrow, muted, primary_button, select, text, title};
use crate::ui::{LOGO, Scene, Target};

pub fn welcome(ui: &mut Ui, scene: &mut Scene) {
    let logo = scene.asset(ui, "logo", LOGO);
    window(ui, scene, "willkommen", Side::Center, vec2(480.0, 510.0), |ui, scene| {
        let (theme, language) = (scene.theme, scene.text);
        let (area, _) = ui.allocate_exact_size(vec2(84.0, 84.0), egui::Sense::hover());
        cover_image(ui, &logo, area, 16);
        ui.add_space(6.0);
        eyebrow(ui, theme, language.t("Dein zweiter Bildschirm"));
        title(ui, theme, language.t("Willkommen bei Engine Room"));
        let copy =
            "Richte deinen Monitor in wenigen Sekunden ein. Alles lässt sich später in den Einstellungen ändern.";
        muted(ui, theme, 12.5, language.t(copy));
        ui.add_space(8.0);

        text(ui, theme, 12.5, language.t("Sprache"));
        let languages = ["Deutsch".to_string(), "English".to_string()];
        let current = usize::from(scene.app.preferences.is_english());
        if let Some(index) = select(ui, theme, "willkommen-sprache", Some(current), "", &languages) {
            scene.app.preferences.language = Some(if index == 1 { "en" } else { "de" }.into());
            scene.app.settings_changed();
        }
        text(ui, theme, 12.5, language.t("Design"));
        let themes: Vec<String> = COLOR_PROFILES.iter().map(|profile| language.t(profile.name).to_string()).collect();
        let current = profile_index(scene.app.preferences.theme.as_deref());
        if let Some(index) = select(ui, theme, "willkommen-design", Some(current), "", &themes) {
            scene.app.preferences.theme = Some(COLOR_PROFILES[index].id.into());
            scene.app.settings_changed();
        }
        ui.add_space(6.0);
        let mut choice = |label: &str, default: bool| {
            let id = Id::new(("willkommen", label));
            let checked = ui.data(|data| data.get_temp(id)).unwrap_or(default);
            let value = checkbox(ui, theme, checked, language.t(label)).unwrap_or(checked);
            ui.data_mut(|data| data.insert_temp(id, value));
            value
        };
        let shortcut = choice("Desktop-Verknüpfung erstellen", true);
        let autostart = choice("Mit Windows starten", false);
        ui.add_space(8.0);
        if primary_button(ui, theme, language.t("Engine Room einrichten →")).clicked() {
            scene.app.finish_welcome(shortcut, autostart);
        }
    });
}

struct Page {
    title: &'static str,
    copy: &'static str,
    target: Target,
}

const PAGES: [Page; 5] = [
    Page {
        title: "Systemwerte auf einen Blick",
        copy: "CPU, Arbeitsspeicher, Grafik und Netzwerk werden hier laufend angezeigt. Tippe auf „Verlauf“, um Messwerte zu vergleichen.",
        target: Target::CpuCard,
    },
    Page {
        title: "SideBot und SideBrows",
        copy: "Über die Taste ganz links wechselst du zwischen Dashboard, SideBrows und SideBot.",
        target: Target::SectionButton,
    },
    Page {
        title: "Spiele und Launcher",
        copy: "Engine Room erkennt viele Spiele automatisch. Hier findest du außerdem deine erkannten Launcher und die Spielebibliothek.",
        target: Target::GameCard,
    },
    Page {
        title: "Menü & Layout",
        copy: "Im Menü findest du Einstellungen, Taskmanager, Stilprofile und Schnellstarter.",
        target: Target::MenuButton,
    },
    Page {
        title: "Deine Apps",
        copy: "Lege bis zu sechs App-Favoriten an und starte sie direkt von dieser Karte.",
        target: Target::QuickAppsCard,
    },
];

pub fn tutorial(ui: &mut Ui, scene: &mut Scene, step: usize) {
    let (theme, language) = (scene.theme, scene.text);
    let size = vec2(theme.scaled(420.0), theme.scaled(200.0));
    let Some(page) = PAGES.get(step) else {
        scene.app.finish_tutorial();
        return;
    };
    let screen = ui.max_rect();
    // Eine ausgeblendete Kachel hat keine Stelle; dann steht der Text mittig.
    let target = scene.targets.get(&page.target).copied().filter(|area| screen.intersects(*area));

    // Sperrt das Dashboard dahinter und dunkelt alles außer dem Ziel ab.
    Area::new(Id::new("rundgang-hintergrund")).order(Order::Middle).fixed_pos(screen.min).show(ui.ctx(), |ui| {
        ui.allocate_response(screen.size(), egui::Sense::click_and_drag());
        let shade = Color32::from_black_alpha(140);
        let Some(target) = target.map(|area| area.expand(5.0)) else {
            ui.painter().rect_filled(screen, 0, shade);
            return;
        };
        let bands = [
            screen.with_max_y(target.top()),
            screen.with_min_y(target.bottom()),
            egui::Rect::from_min_max(pos2(screen.left(), target.top()), pos2(target.left(), target.bottom())),
            egui::Rect::from_min_max(pos2(target.right(), target.top()), pos2(screen.right(), target.bottom())),
        ];
        for band in bands.into_iter().filter(|band| band.is_positive()) {
            ui.painter().rect_filled(band, 0, shade);
        }
        ui.painter().rect_stroke(target, 14, Stroke::new(3.0_f32, theme.glow), StrokeKind::Outside);
    });

    let position = target.map_or(screen.center() - size / 2.0, |target| {
        let below = target.bottom() + 16.0;
        let y = if below + size.y < screen.bottom() { below } else { target.top() - size.y - 16.0 };
        let x = (target.center().x - size.x / 2.0).clamp(screen.left() + 12.0, screen.right() - size.x - 12.0);
        pos2(x, y.max(screen.top() + 12.0))
    });
    Area::new(Id::new("rundgang")).order(Order::Foreground).pivot(Align2::LEFT_TOP).fixed_pos(position).show(
        ui.ctx(),
        |ui| {
            let frame = Frame::new()
                .fill(theme.card_end)
                .stroke(Stroke::new(1.0_f32, theme.glow))
                .corner_radius(16)
                .inner_margin(Margin::same(18));
            frame.show(ui, |ui| {
                ui.set_width(size.x - 36.0);
                ui.set_min_height(size.y - 36.0);
                let label = language.f("Engine Room kurz erklärt · {}/{}", &[&(step + 1), &PAGES.len()]);
                eyebrow(ui, theme, &label);
                title(ui, theme, language.t(page.title));
                text(ui, theme, 13.0, language.t(page.copy));
                ui.add_space(6.0);
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    let last = step + 1 == PAGES.len();
                    if primary_button(ui, theme, language.t(if last { "Fertig ✓" } else { "Weiter →" })).clicked() {
                        if last {
                            scene.app.finish_tutorial();
                        } else {
                            scene.app.view.dialog = Some(Dialog::Tutorial(step + 1));
                        }
                    }
                    if button(ui, theme, language.t("Tutorial überspringen")).clicked() {
                        scene.app.finish_tutorial();
                    }
                });
            });
        },
    );
}
