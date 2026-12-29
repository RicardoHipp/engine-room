//! SideBot: Chats, Übersetzer und Einstellungen.

use serde_json::json;

use super::Dashboard;
use super::backend::Event;
use crate::services::sidebot::{
    Assistant, Chat, Config, MAX_CHATS, MAX_CUSTOM_SKILLS, Message, Provider, Question, Skill, Storage, Store,
    chat_title, system_prompt, translation_request,
};

/// Sprachen des Übersetzers (deutsche Namen, auch im Auftrag an die KI).
pub const TRANSLATION_LANGUAGES: [&str; 8] =
    ["Deutsch", "Englisch", "Französisch", "Spanisch", "Türkisch", "Russisch", "Ukrainisch", "Arabisch"];

pub struct Translator {
    pub open: bool,
    pub source: String,
    /// `None` erkennt die Sprache.
    pub from: Option<usize>,
    pub to: usize,
    pub result: String,
    pub busy: bool,
}

/// Eingaben im Einstellungsfenster; übernommen erst beim Speichern.
#[derive(Default)]
pub struct Draft {
    pub config: Config,
    pub new_key: String,
    pub skill_name: String,
    pub skill_prompt: String,
    pub models: Vec<String>,
    pub message: Option<Result<String, String>>,
    pub busy: bool,
}

pub struct SideBot {
    storage: Storage,
    pub store: Store,
    /// Nicht lesbarer Speicher wird nie überschrieben.
    pub load_error: Option<String>,
    pub active_chat: u64,
    pub input: String,
    pub web_search: bool,
    /// Wartet auf eine Antwort: (Chat, Zwischenstand).
    pub waiting: Option<(u64, String)>,
    pub translator: Translator,
    pub draft: Draft,
}

impl SideBot {
    pub fn new(data_directory: &std::path::Path) -> Self {
        let storage = Storage::new(data_directory);
        let (store, load_error) = match storage.load() {
            Ok(store) => (store, None),
            Err(error) => (Store::default(), Some(error)),
        };
        Self {
            storage,
            active_chat: store.chats.first().map_or(0, |chat| chat.id),
            store,
            load_error,
            input: String::new(),
            web_search: true,
            waiting: None,
            translator: Translator {
                open: false,
                source: String::new(),
                from: None,
                to: 0,
                result: String::new(),
                busy: false,
            },
            draft: Draft::default(),
        }
    }

    pub fn active(&self) -> Option<&Chat> {
        self.store.chats.iter().find(|chat| chat.id == self.active_chat)
    }

    pub fn new_chat(&mut self) {
        let id = self.store.chats.iter().map(|chat| chat.id).max().unwrap_or(0) + 1;
        self.store.chats.insert(0, Chat { id, ..Chat::default() });
        self.store.chats.truncate(MAX_CHATS);
        self.active_chat = id;
    }

    pub fn delete_chat(&mut self, id: u64) {
        self.store.chats.retain(|chat| chat.id != id);
        if self.active_chat == id {
            self.active_chat = self.store.chats.first().map_or(0, |chat| chat.id);
        }
        self.save();
    }

    pub fn save(&mut self) {
        if self.load_error.is_none()
            && let Err(error) = self.storage.save(&self.store)
        {
            self.draft.message = Some(Err(error));
        }
    }

    pub fn open_settings(&mut self) {
        self.draft = Draft { config: self.store.config.clone(), ..Draft::default() };
    }

    /// Übernimmt Einstellungen samt neu eingegebenem Schlüssel.
    pub fn save_settings(&mut self) {
        let provider = self.draft.config.provider;
        let key = std::mem::take(&mut self.draft.new_key);
        if !key.trim().is_empty() {
            self.draft.config.access_mut(provider).key = key.trim().chars().take(512).collect();
        }
        self.store.config = self.draft.config.clone();
        self.save();
    }

    pub fn delete_key(&mut self, provider: Provider) {
        self.draft.config.access_mut(provider).key.clear();
        self.store.config.access_mut(provider).key.clear();
        self.save();
    }

    pub fn delete_all_chats(&mut self) {
        self.store.chats.clear();
        self.active_chat = 0;
        self.save();
    }

    pub fn add_skill(&mut self) {
        let draft = &mut self.draft;
        let (name, prompt) = (draft.skill_name.trim().to_string(), draft.skill_prompt.trim().to_string());
        if name.is_empty() || prompt.is_empty() || draft.config.skills.len() >= MAX_CUSTOM_SKILLS {
            return;
        }
        let number = (1..).find(|n| !draft.config.skills.iter().any(|s| s.id == format!("eigener-{n}"))).unwrap_or(0);
        draft.config.skills.push(Skill { id: format!("eigener-{number}"), name, prompt });
        draft.skill_name.clear();
        draft.skill_prompt.clear();
    }
}

impl Dashboard {
    pub fn send_to_sidebot(&mut self) {
        let content = self.sidebot.input.trim().to_string();
        if content.is_empty() || self.sidebot.waiting.is_some() {
            return;
        }
        if self.sidebot.active().is_none() {
            self.sidebot.new_chat();
        }
        self.sidebot.input.clear();
        let chat_id = self.sidebot.active_chat;
        let Some(chat) = self.sidebot.store.chats.iter_mut().find(|chat| chat.id == chat_id) else {
            return;
        };
        if chat.title.is_empty() {
            chat.title = chat_title(&content);
        }
        chat.messages.push(Message::user(content));
        let messages = chat.messages.clone();
        self.sidebot.save();

        let config = self.sidebot.store.config.clone();
        let web_search = self.sidebot.web_search && config.web_search_allowed;
        let system = system_prompt(&config, self.text.english);
        let telemetry = Some(self.telemetry());
        let progress = self.text.f("Ich frage {} …", &[&config.provider.title()]);
        self.sidebot.waiting = Some((chat_id, progress));
        self.backend.run(move |emitter| {
            let question = Question { messages: &messages, system: &system, web_search, telemetry };
            let result = Assistant::new(config).ask(&question, |text| {
                emitter.emit(Event::SideBotProgress { chat: chat_id, text: text.into() });
            });
            emitter.emit(Event::SideBotAnswer { chat: chat_id, result });
        });
    }

    pub(super) fn on_sidebot_answer(&mut self, chat_id: u64, result: Result<Message, String>) {
        self.sidebot.waiting = None;
        let message = result.unwrap_or_else(|error| Message {
            from_assistant: true,
            content: self.text.f("Fehler: {}", &[&self.text.error(&error)]),
            sources: Vec::new(),
        });
        if let Some(chat) = self.sidebot.store.chats.iter_mut().find(|chat| chat.id == chat_id) {
            chat.messages.push(message);
        }
        self.sidebot.save();
    }

    pub fn translate(&mut self) {
        let translator = &mut self.sidebot.translator;
        if translator.source.trim().is_empty() || translator.busy {
            return;
        }
        translator.busy = true;
        translator.result = self.text.t("Übersetzung läuft …").into();
        let from = translator.from.map(|index| TRANSLATION_LANGUAGES[index]);
        let to = TRANSLATION_LANGUAGES[translator.to];
        let (system, message) = translation_request(translator.source.trim(), from, to, self.text.english);
        let config = self.sidebot.store.config.clone();
        self.backend.run(move |emitter| {
            let question = Question { messages: &[message], system: &system, web_search: false, telemetry: None };
            let result = Assistant::new(config).ask(&question, |_| {}).map(|answer| answer.content);
            emitter.emit(Event::SideBotTranslation(result));
        });
    }

    pub(super) fn on_translation(&mut self, result: Result<String, String>) {
        let translator = &mut self.sidebot.translator;
        translator.busy = false;
        translator.result = result.unwrap_or_else(|error| self.text.f("Fehler: {}", &[&self.text.error(&error)]));
    }

    pub fn test_sidebot(&mut self) {
        self.sidebot.save_settings();
        self.sidebot.draft.busy = true;
        self.sidebot.draft.message = Some(Ok(self.text.t("Verbindung wird geprüft …").into()));
        let config = self.sidebot.store.config.clone();
        self.backend.run(move |emitter| {
            let result = Assistant::new(config).test_connection().map(String::from);
            emitter.emit(Event::SideBotTest(result));
        });
    }

    pub fn load_ollama_models(&mut self) {
        let config = self.sidebot.draft.config.clone();
        self.backend.run(move |emitter| emitter.emit(Event::SideBotModels(Assistant::new(config).ollama_models())));
    }

    pub(super) fn on_ollama_models(&mut self, result: Result<Vec<String>, String>) {
        let draft = &mut self.sidebot.draft;
        match result {
            Ok(models) if models.is_empty() => {
                draft.message = Some(Err(self.text.t("Keine installierten Ollama-Modelle gefunden.").into()));
            }
            Ok(models) => draft.models = models,
            Err(message) => draft.message = Some(Err(self.text.error(&message))),
        }
    }

    /// Aggregierte Messwerte für Leistungstipps, ohne Prozesse oder Dateien.
    fn telemetry(&self) -> serde_json::Value {
        let snapshot = &self.data.snapshot;
        let gpus: Vec<_> = self
            .selected_gpus()
            .iter()
            .map(|gpu| {
                json!({
                    "modell": gpu.model,
                    "auslastungProzent": gpu.load.map(f32::round),
                    "temperaturCelsius": gpu.temperature.map(f32::round),
                    "vramProzent": gpu.vram_percent().map(f64::round),
                })
            })
            .collect();
        let warnings: Vec<_> =
            self.warnings().iter().map(|w| format!("{}: {:.0} {}", w.label, w.value, w.unit)).collect();
        json!({
            "cpu": {
                "modell": snapshot.cpu.name,
                "auslastungProzent": snapshot.cpu.load.round(),
                "temperaturCelsius": snapshot.cpu.temperature.map(f32::round),
            },
            "ram": {
                "belegtProzent": snapshot.memory.used_percent().round(),
                "gesamtGB": snapshot.memory.total / 1_073_741_824,
            },
            "gpu": gpus,
            "warnungen": warnings,
        })
    }
}
