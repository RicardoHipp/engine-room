//! SideBot: Chatliste, Verlauf, Eingabe und Übersetzer.

use egui::{Align, Color32, Frame, Key, Layout, Margin, Modifiers, Rect, ScrollArea, Sense, Ui, pos2, vec2};

use super::Scene;
use super::theme::mix;
use super::widgets::{
    IconShape, button, card_panel, checkbox, empty_state, eyebrow, icon, icon_button, inside, muted, one_line,
    primary_button, readable_on, select, strong, text, text_area, title,
};
use crate::app::Dialog;
use crate::app::sidebot::TRANSLATION_LANGUAGES;
use crate::platform::shell;
use crate::services::sidebot::Provider;

const SIDEBAR_WIDTH: f32 = 250.0;
const TRANSLATOR_WIDTH: f32 = 340.0;
const GAP: f32 = 12.0;

pub fn show(ui: &mut Ui, scene: &mut Scene) {
    let area = ui.available_rect_before_wrap();
    let sidebar = area.with_max_x(area.left() + scene.theme.scaled(SIDEBAR_WIDTH).min(area.width() * 0.35));
    let mut main = area.with_min_x(sidebar.right() + GAP);
    if scene.app.sidebot.translator.open {
        let panel = area.with_min_x((area.right() - scene.theme.scaled(TRANSLATOR_WIDTH)).max(main.left() + 200.0));
        main.set_right(panel.left() - GAP);
        panel_content(ui, scene, panel, translator);
    }
    panel_content(ui, scene, sidebar, chat_list);
    panel_content(ui, scene, main, conversation);
}

fn panel_content(ui: &mut Ui, scene: &mut Scene, area: Rect, content: impl FnOnce(&mut Ui, &mut Scene)) {
    card_panel(ui, scene.theme, area);
    inside(ui, area.shrink(16.0), Layout::top_down(Align::Min), |ui| {
        ui.set_clip_rect(area.shrink(2.0).intersect(ui.clip_rect()));
        content(ui, scene);
    });
}

fn wide_button(ui: &mut Ui, scene: &Scene, label: &str) -> bool {
    ui.allocate_ui_with_layout(
        vec2(ui.available_width(), scene.theme.button_height().max(34.0)),
        Layout::top_down_justified(Align::Min),
        |ui| button(ui, scene.theme, label).clicked(),
    )
    .inner
}

fn chat_list(ui: &mut Ui, scene: &mut Scene) {
    let (theme, language) = (scene.theme, scene.text);
    ui.horizontal(|ui| {
        ui.label(egui::RichText::new(icon::SPARKLE).font(theme.icon(22.0)).color(theme.glow));
        ui.vertical(|ui| {
            ui.spacing_mut().item_spacing.y = 0.0;
            strong(ui, theme, 15.0, "SideBot");
            muted(ui, theme, 11.0, language.t("Dein KI-Assistent"));
        });
    });
    ui.add_space(6.0);
    if wide_button(ui, scene, &format!("+ {}", language.t("Neuer Chat"))) {
        scene.app.sidebot.new_chat();
    }
    if wide_button(ui, scene, &format!("⇄ {}", language.t("Übersetzen"))) {
        scene.app.sidebot.translator.open = true;
    }
    ui.add_space(6.0);
    eyebrow(ui, theme, language.t("Chatverläufe"));
    let (mut opened, mut deleted) = (None, None);
    let height = ui.available_height() - theme.button_height().max(34.0) - 10.0;
    ScrollArea::vertical().id_salt("chats").auto_shrink(false).max_height(height).show(ui, |ui| {
        ui.spacing_mut().item_spacing.y = 3.0;
        for chat in &scene.app.sidebot.store.chats {
            let active = chat.id == scene.app.sidebot.active_chat;
            let (area, response) =
                ui.allocate_exact_size(vec2(ui.available_width(), theme.scaled(32.0)), Sense::click());
            if active || response.hovered() {
                ui.painter().rect_filled(area, 8, mix(theme.accent, theme.card_end, if active { 0.3 } else { 0.15 }));
            }
            inside(ui, area.shrink2(vec2(8.0, 2.0)), Layout::right_to_left(Align::Center), |ui| {
                if icon_button(ui, theme, icon::CLOSE, 22.0, IconShape::Plain, language.t("Chat löschen")).clicked() {
                    deleted = Some(chat.id);
                }
                ui.with_layout(Layout::left_to_right(Align::Center), |ui| {
                    let name = if chat.title.is_empty() { language.t("Neuer Chat") } else { &chat.title };
                    one_line(ui, theme.regular(12.5), theme.text, name);
                });
            });
            if response.clicked() {
                opened = Some(chat.id);
            }
        }
    });
    if let Some(id) = opened {
        scene.app.sidebot.active_chat = id;
    }
    if let Some(id) = deleted {
        scene.app.sidebot.delete_chat(id);
    }
    if wide_button(ui, scene, language.t("SideBot-Einstellungen")) {
        scene.app.open(Dialog::SideBotSettings);
    }
}

fn conversation(ui: &mut Ui, scene: &mut Scene) {
    let (theme, language) = (scene.theme, scene.text);
    let chat_title = scene.app.sidebot.active().map(|chat| chat.title.clone()).filter(|title| !title.is_empty());
    let chat_title = chat_title.unwrap_or_else(|| language.t("Neuer Chat").into());
    ui.allocate_ui_with_layout(
        vec2(ui.available_width(), theme.scaled(46.0)),
        Layout::right_to_left(Align::Center),
        |ui| {
            let hint = language.t("SideBot-Einstellungen");
            if icon_button(ui, theme, icon::SETTINGS, 34.0, IconShape::Square, hint).clicked() {
                scene.app.open(Dialog::SideBotSettings);
            }
            let current = scene.app.sidebot.store.config.provider;
            let index = Provider::ALL.iter().position(|&provider| provider == current);
            let names = Provider::ALL.map(|provider| provider.title().to_string());
            let chosen = ui
                .allocate_ui(vec2(theme.scaled(190.0), theme.button_height()), |ui| {
                    select(ui, theme, "chat-anbieter", index, "", &names)
                })
                .inner;
            if let Some(index) = chosen {
                scene.app.sidebot.store.config.provider = Provider::ALL[index];
                scene.app.sidebot.save();
            }
            ui.with_layout(Layout::top_down(Align::Min), |ui| {
                ui.spacing_mut().item_spacing.y = 2.0;
                eyebrow(ui, theme, language.t("Engine Room KI"));
                one_line(ui, theme.bold(18.0), theme.text, &chat_title);
            });
        },
    );
    ui.add_space(4.0);
    let height = (ui.available_height() - theme.scaled(112.0)).max(80.0);
    let size = vec2(ui.available_width(), height);
    ui.allocate_ui_with_layout(size, Layout::top_down(Align::Min), |ui| messages(ui, scene));
    compose(ui, scene);
}

fn messages(ui: &mut Ui, scene: &mut Scene) {
    let (theme, language) = (scene.theme, scene.text);
    let sidebot = &scene.app.sidebot;
    let messages = sidebot.active().map(|chat| chat.messages.as_slice()).unwrap_or_default();
    if messages.is_empty() && sidebot.waiting.is_none() {
        let hint = match &sidebot.load_error {
            Some(error) => error,
            None => language
                .t("Stelle eine Frage. SideBot kennt die Messwerte deines PCs und hilft bei allgemeinen Themen."),
        };
        empty_state(ui, theme, hint);
        return;
    }
    ScrollArea::vertical().id_salt(("chat", sidebot.active_chat)).auto_shrink(false).stick_to_bottom(true).show(
        ui,
        |ui| {
            for message in messages {
                bubble(ui, scene, message.from_assistant, |ui, color| {
                    let content = egui::RichText::new(&message.content).font(theme.regular(13.0)).color(color);
                    ui.add(egui::Label::new(content).halign(Align::Min).selectable(true));
                    if !message.sources.is_empty() {
                        muted(ui, theme, 11.0, language.t("Quellen"));
                    }
                    for source in &message.sources {
                        let label = egui::RichText::new(&source.title).font(theme.regular(11.5));
                        if ui.link(label).on_hover_text(&source.url).clicked() {
                            let _ = shell::open_web(&source.url);
                        }
                    }
                });
            }
            if let Some((chat, progress)) = &sidebot.waiting
                && *chat == sidebot.active_chat
            {
                bubble(ui, scene, true, |ui, color| {
                    ui.label(egui::RichText::new(format!("··· {progress}")).font(theme.regular(13.0)).color(color));
                });
            }
        },
    );
}

/// Sprechblase: Antworten links, eigene Nachrichten rechts.
fn bubble(ui: &mut Ui, scene: &Scene, from_assistant: bool, content: impl FnOnce(&mut Ui, Color32)) {
    let theme = scene.theme;
    let fill = if from_assistant { theme.field } else { theme.accent };
    let color = if from_assistant { theme.text } else { readable_on(theme.accent) };
    let width = ui.available_width();
    let align = if from_assistant { Align::Min } else { Align::Max };
    ui.with_layout(Layout::top_down(align), |ui| {
        ui.set_max_width(width);
        Frame::new().fill(fill).corner_radius(12).inner_margin(Margin::symmetric(14, 10)).show(ui, |ui| {
            ui.set_max_width(width * 0.78);
            if from_assistant {
                ui.with_layout(Layout::top_down(Align::Min), |ui| content(ui, color));
            } else {
                content(ui, color);
            }
        });
    });
    ui.add_space(4.0);
}

fn compose(ui: &mut Ui, scene: &mut Scene) {
    let (theme, language) = (scene.theme, scene.text);
    let id = egui::Id::new("sidebot-eingabe");
    // Vor dem Textfeld abfangen, sonst fügt es eine Zeile ein.
    let has_focus = ui.memory(|memory| memory.has_focus(id));
    // (consume_key allein würde auch Umschalt+Enter schlucken.)
    let mut send =
        has_focus && ui.input_mut(|input| !input.modifiers.shift && input.consume_key(Modifiers::NONE, Key::Enter));
    let idle = scene.app.sidebot.waiting.is_none();
    let area = ui.available_rect_before_wrap();
    let field_area = Rect::from_min_max(
        pos2(area.left(), area.top() + 8.0),
        pos2(area.right() - 52.0, area.top() + 8.0 + theme.scaled(58.0)),
    );
    let hint = language.t("Schreibe eine Nachricht …");
    ui.scope_builder(egui::UiBuilder::new().max_rect(field_area), |ui| {
        ScrollArea::vertical().id_salt("eingabe").max_height(field_area.height()).show(ui, |ui| {
            ui.add(text_area(theme, &mut scene.app.sidebot.input, hint, 12_000, 2).id(id));
        });
    });
    let button_area = Rect::from_center_size(pos2(area.right() - 22.0, field_area.center().y), vec2(44.0, 44.0));
    inside(ui, button_area, Layout::top_down(Align::Center), |ui| {
        ui.add_enabled_ui(idle, |ui| {
            send |= icon_button(ui, theme, icon::SEND, 42.0, IconShape::Circle, language.t("Senden")).clicked();
        });
    });
    let options_area = Rect::from_min_max(pos2(area.left(), field_area.bottom() + 6.0), area.max);
    inside(
        ui,
        options_area.with_max_y(options_area.top() + theme.scaled(22.0)),
        Layout::left_to_right(Align::Center),
        |ui| {
            let allowed = scene.app.sidebot.store.config.web_search_allowed;
            ui.add_enabled_ui(allowed, |ui| {
                let checked = scene.app.sidebot.web_search && allowed;
                if let Some(value) = checkbox(ui, theme, checked, language.t("Websuche")) {
                    scene.app.sidebot.web_search = value;
                }
            });
            muted(ui, theme, 11.0, language.t("Enter sendet · Umschalt+Enter neue Zeile"));
        },
    );
    if send {
        scene.app.send_to_sidebot();
    }
}

fn translator(ui: &mut Ui, scene: &mut Scene) {
    let (theme, language) = (scene.theme, scene.text);
    let mut run = false;
    let panel = &mut scene.app.sidebot.translator;
    ui.allocate_ui_with_layout(
        vec2(ui.available_width(), theme.scaled(46.0)),
        Layout::right_to_left(Align::Min),
        |ui| {
            if icon_button(ui, theme, icon::CLOSE, 32.0, IconShape::Square, language.t("Schließen")).clicked() {
                panel.open = false;
            }
            ui.with_layout(Layout::top_down(Align::Min), |ui| {
                eyebrow(ui, theme, "SideBot");
                title(ui, theme, language.t("Übersetzen"));
            });
        },
    );
    ui.add_space(6.0);
    text(ui, theme, 12.5, language.t("Text"));
    ScrollArea::vertical().id_salt("quelle").max_height(theme.scaled(170.0)).show(ui, |ui| {
        ui.add(text_area(theme, &mut panel.source, language.t("Text zum Übersetzen"), 12_000, 7));
    });
    let languages: Vec<String> = TRANSLATION_LANGUAGES.iter().map(|name| language.t(name).to_string()).collect();
    let from_options: Vec<String> =
        std::iter::once(language.t("Sprache automatisch erkennen").to_string()).chain(languages.clone()).collect();
    if let Some(index) = select(ui, theme, "von", Some(panel.from.map_or(0, |index| index + 1)), "", &from_options) {
        panel.from = index.checked_sub(1);
    }
    muted(ui, theme, 13.0, "↓");
    if let Some(index) = select(ui, theme, "nach", Some(panel.to), "", &languages) {
        panel.to = index;
    }
    ui.add_enabled_ui(!panel.busy, |ui| run = primary_button(ui, theme, language.t("Übersetzen")).clicked());
    if !panel.result.is_empty() {
        ui.add_space(6.0);
        ScrollArea::vertical().id_salt("ergebnis").show(ui, |ui| {
            Frame::new().fill(theme.field).corner_radius(10).inner_margin(Margin::same(12)).show(ui, |ui| {
                ui.set_width(ui.available_width());
                let result = egui::RichText::new(&panel.result).font(theme.regular(13.0)).color(theme.text);
                ui.add(egui::Label::new(result).selectable(true));
            });
        });
    }
    if run {
        scene.app.translate();
    }
}
