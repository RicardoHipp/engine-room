//! Einstellungen des SideBot: Anbieter, Gedächtnis, Skills und Chats.

use egui::{Align, CollapsingHeader, Layout, ScrollArea, Ui, vec2};

use super::{Side, window, window_header};
use crate::platform::shell;
use crate::services::sidebot::{BUILT_IN_SKILLS, MAX_MEMORY_FIELDS, MemoryField, Provider};
use crate::ui::Scene;
use crate::ui::theme::Theme;
use crate::ui::widgets::{
    IconShape, button, checkbox, icon, icon_button, message, muted, primary_button, select, strong, text, text_area,
    text_field,
};

pub fn show(ui: &mut Ui, scene: &mut Scene) {
    window(ui, scene, "sidebot-einstellungen", Side::Right, vec2(480.0, 0.0), |ui, scene| {
        let (theme, language) = (scene.theme, scene.text);
        window_header(ui, scene, language.t("Anpassung"), language.t("SideBot-Einstellungen"));
        let height = ui.available_height() - theme.scaled(52.0);
        ScrollArea::vertical().id_salt("sidebot").auto_shrink(false).max_height(height).show(ui, |ui| {
            ui.set_max_width(ui.available_width() - 12.0);
            provider(ui, scene);
            ui.add_space(8.0);
            group(ui, theme, language.t("Datenschutz & Verhalten"), |ui| behaviour(ui, scene));
            group(ui, theme, language.t("Plugins & Skills"), |ui| skills(ui, scene));
            group(ui, theme, language.t("Chatverläufe verwalten"), |ui| {
                let hint = "Chats bleiben lokal verschlüsselt auf diesem Windows-Benutzerkonto.";
                muted(ui, theme, 11.5, language.t(hint));
                if button(ui, theme, language.t("Alle Chatverläufe löschen")).clicked() {
                    scene.app.sidebot.delete_all_chats();
                    scene.app.sidebot.draft.message = Some(Ok(language.t("Chatverläufe gelöscht.").into()));
                }
            });
        });
        ui.with_layout(Layout::bottom_up(Align::Min), |ui| {
            if primary_button(ui, theme, language.t("Einstellungen speichern")).clicked() {
                scene.app.sidebot.save_settings();
                if scene.app.sidebot.load_error.is_none() {
                    scene.app.view.dialog = None;
                }
            }
        });
    });
}

fn group(ui: &mut Ui, theme: &Theme, title: &str, content: impl FnOnce(&mut Ui)) {
    let title = egui::RichText::new(title).font(theme.bold(13.0)).color(theme.text);
    CollapsingHeader::new(title).show(ui, content);
    ui.add_space(4.0);
}

/// Hinweis zum Anlegen des Schlüssels je Anbieter.
fn key_hint(provider: Provider) -> &'static str {
    match provider {
        Provider::OpenAi => {
            "Melde dich an, erstelle einen geheimen Key und füge ihn hier ein. API-Aufrufe können kostenpflichtig sein."
        }
        Provider::Gemini => "Erstelle dort einen Gemini-Key und füge ihn hier ein.",
        Provider::Anthropic => {
            "Claude Code verwendet einen anderen Anmeldeweg; hier wird ein API-Key benötigt. Die API kann separat kostenpflichtig sein."
        }
        Provider::Nvidia => "Wähle ein verfügbares API-Modell. Limits und Kosten hängen vom NVIDIA-Angebot ab.",
        Provider::Ollama => {
            "Ollama benötigt keinen API-Key. Installiere Ollama, starte die App und lade ein Modell, zum Beispiel mit „ollama pull qwen2.5-coder:7b“."
        }
    }
}

fn provider(ui: &mut Ui, scene: &mut Scene) {
    let (theme, language) = (scene.theme, scene.text);
    if let Some(error) = &scene.app.sidebot.load_error {
        message(ui, theme, &Err(error.clone()));
    }
    text(ui, theme, 12.5, language.t("Anbieter"));
    let names = Provider::ALL.map(|provider| provider.title().to_string());
    let draft = &mut scene.app.sidebot.draft;
    let current = draft.config.provider;
    let index = Provider::ALL.iter().position(|&provider| provider == current);
    if let Some(index) = select(ui, theme, "anbieter", index, "", &names) {
        draft.config.provider = Provider::ALL[index];
        draft.new_key.clear();
        draft.message = None;
    }
    let current = draft.config.provider;
    let mut delete_key = false;
    if current.needs_key() {
        text(ui, theme, 12.5, language.t("API-Key"));
        ui.add(text_field(theme, &mut draft.new_key, language.t("Neuen Key einfügen"), 512).password(true));
        let has_key = !draft.config.access(current).key.is_empty();
        let state = if has_key { "API-Key lokal verschlüsselt gespeichert" } else { "Noch kein Key gespeichert" };
        muted(ui, theme, 11.5, language.t(state));
        delete_key = has_key && button(ui, theme, language.t("Gespeicherten Key löschen")).clicked();
    } else {
        text(ui, theme, 12.5, language.t("Ollama-Adresse"));
        ui.add(text_field(theme, &mut draft.config.ollama_url, "http://127.0.0.1:11434", 160));
    }
    text(ui, theme, 12.5, language.t("Modell"));
    ui.add(text_field(theme, &mut draft.config.access_mut(current).model, current.default_model(), 120));
    if current == Provider::Ollama && !draft.models.is_empty() {
        let chosen = draft.models.iter().position(|model| *model == draft.config.ollama.model);
        let models = draft.models.clone();
        let placeholder = language.t("Installiertes Modell wählen");
        if let Some(index) = select(ui, theme, "ollama-modelle", chosen, placeholder, &models) {
            draft.config.ollama.model.clone_from(&models[index]);
        }
    }
    if delete_key {
        scene.app.sidebot.delete_key(current);
    }
    ui.horizontal(|ui| {
        if current == Provider::Ollama && button(ui, theme, language.t("Installierte Modelle laden")).clicked() {
            scene.app.load_ollama_models();
        }
        let idle = !scene.app.sidebot.draft.busy;
        if ui.add_enabled_ui(idle, |ui| button(ui, theme, language.t("Verbindung testen")).clicked()).inner {
            scene.app.test_sidebot();
        }
    });
    if let Some(status) = &scene.app.sidebot.draft.message {
        message(ui, theme, status);
    }
    muted(ui, theme, 11.5, language.t(key_hint(current)));
    let link = if current.needs_key() { "Key erstellen ↗" } else { "Ollama herunterladen ↗" };
    if ui.link(egui::RichText::new(language.t(link)).font(theme.regular(12.0))).clicked() {
        let _ = shell::open_web(current.key_page());
    }
}

fn behaviour(ui: &mut Ui, scene: &mut Scene) {
    let (theme, language) = (scene.theme, scene.text);
    let hint = "API-Schlüssel werden mit Windows-Benutzer-Verschlüsselung lokal gespeichert. Nachrichten gehen an den gewählten Anbieter; es können API-Kosten entstehen. Ollama läuft auf deinem PC, die Websuche sendet Suchbegriffe an DuckDuckGo.";
    muted(ui, theme, 11.5, language.t(hint));
    let config = &mut scene.app.sidebot.draft.config;
    text(ui, theme, 12.5, language.t("Eigene Anweisungen"));
    ui.add(text_area(theme, &mut config.instructions, language.t("Wie soll SideBot antworten?"), 3000, 3));
    if let Some(value) = checkbox(ui, theme, config.memory_enabled, language.t("Gedächtnis verwenden")) {
        config.memory_enabled = value;
    }
    let hint =
        "Füge einzelne Infos als Felder hinzu. Nur aktivierte Gedächtnisfelder werden an den KI-Anbieter übertragen.";
    muted(ui, theme, 11.5, language.t(hint));
    let mut removed = None;
    for (index, field) in config.memory.iter_mut().enumerate() {
        ui.push_id(index, |ui| {
            ui.horizontal(|ui| {
                if let Some(value) = checkbox(ui, theme, field.enabled, "") {
                    field.enabled = value;
                }
                let width = ui.available_width() - 40.0;
                let label = text_field(theme, &mut field.label, language.t("Bezeichnung"), 60);
                ui.add_sized([width * 0.36, theme.field_height()], label);
                let value = text_field(theme, &mut field.value, language.t("Information"), 500);
                ui.add_sized([width * 0.64 - 8.0, theme.field_height()], value);
                if icon_button(ui, theme, icon::CLOSE, 28.0, IconShape::Plain, language.t("Feld entfernen")).clicked() {
                    removed = Some(index);
                }
            });
        });
    }
    if let Some(index) = removed {
        config.memory.remove(index);
    }
    ui.horizontal(|ui| {
        let has_room = config.memory.len() < MAX_MEMORY_FIELDS;
        if ui.add_enabled_ui(has_room, |ui| button(ui, theme, language.t("+ Gedächtnisfeld")).clicked()).inner {
            config.memory.push(MemoryField { enabled: true, ..MemoryField::default() });
        }
        if !config.memory.is_empty() && button(ui, theme, language.t("Gedächtnis löschen")).clicked() {
            config.memory.clear();
        }
    });
}

fn skills(ui: &mut Ui, scene: &mut Scene) {
    let (theme, language) = (scene.theme, scene.text);
    let config = &mut scene.app.sidebot.draft.config;
    if let Some(value) = checkbox(ui, theme, config.web_search_allowed, language.t("Websuche-Plugin für alle Anbieter"))
    {
        config.web_search_allowed = value;
    }
    let mut toggled = None;
    let mut removed = None;
    let built_in = BUILT_IN_SKILLS.iter().map(|&(id, name, _)| (id.to_string(), language.t(name).to_string(), None));
    let custom =
        config.skills.iter().enumerate().map(|(index, skill)| (skill.id.clone(), skill.name.clone(), Some(index)));
    for (id, name, own_index) in built_in.chain(custom).collect::<Vec<_>>() {
        ui.horizontal(|ui| {
            if checkbox(ui, theme, config.active_skills.contains(&id), &name).is_some() {
                toggled = Some(id.clone());
            }
            let hint = language.t("Skill entfernen");
            if own_index.is_some() && icon_button(ui, theme, icon::CLOSE, 24.0, IconShape::Plain, hint).clicked() {
                removed = own_index;
            }
        });
    }
    if let Some(id) = toggled {
        if config.active_skills.contains(&id) {
            config.active_skills.retain(|active| *active != id);
        } else {
            config.active_skills.push(id);
        }
    }
    if let Some(index) = removed {
        let skill = config.skills.remove(index);
        config.active_skills.retain(|active| *active != skill.id);
    }
    strong(ui, theme, 12.5, language.t("Eigener Skill"));
    let draft = &mut scene.app.sidebot.draft;
    ui.add(text_field(theme, &mut draft.skill_name, language.t("Name"), 32));
    ui.add(text_field(theme, &mut draft.skill_prompt, language.t("Anweisung für SideBot"), 500));
    if button(ui, theme, language.t("Skill hinzufügen")).clicked() {
        scene.app.sidebot.add_skill();
    }
}
