//! Alle Einstellungen des Dashboards.
//!
//! Die JSON-Schlüssel entsprechen denen von Sidekick Monitor, damit sich dessen
//! Export (`schema: 1`) ohne Umwege importieren lässt. Unbekannte Schlüssel
//! bleiben erhalten.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};

use crate::model::cards::Card;

pub const MIN_REFRESH_SECONDS: u32 = 1;
pub const MAX_REFRESH_SECONDS: u32 = 30;
pub const DEFAULT_REFRESH_SECONDS: u32 = 2;
pub const MIN_FONT_SIZE: u32 = 11;
pub const MAX_FONT_SIZE: u32 = 22;
pub const DEFAULT_FONT_SIZE: u32 = 14;
pub const MIN_CLOCK_POSITION: u32 = 12;
pub const MAX_CLOCK_POSITION: u32 = 75;
pub const DEFAULT_CLOCK_POSITION: u32 = 50;
pub const MAX_BROWSER_SHORTCUTS: usize = 6;
pub const MAX_QUICK_APP_FAVORITES: usize = 6;
pub const MAX_LAYOUT_PROFILES: usize = 12;
/// Importdateien über dieser Größe werden abgelehnt (Hintergrundbild inklusive).
pub const MAX_IMPORT_BYTES: u64 = 4 * 1024 * 1024;

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct BrowserShortcut {
    #[serde(default)]
    pub title: String,
    #[serde(default)]
    pub url: String,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct WarningSetting {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub enabled: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub threshold: Option<f64>,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct LayoutProfile {
    pub id: String,
    pub name: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub card_order: Option<Vec<String>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub hidden_cards: Option<Vec<String>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub card_slots: Option<BTreeMap<String, usize>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub card_sizes: Option<BTreeMap<String, u8>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub card_gaps_kept: Option<bool>,
}

/// Bildschirm, auf dem das Dashboard immer im Vollbild liegen soll.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct TargetDisplay {
    pub label: String,
    pub width: u32,
    pub height: u32,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Preferences {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub language: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub theme: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub appearance_mode: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub design_system: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub font: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub font_size: Option<u32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub sensor_refresh_seconds: Option<u32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub right_menu_style: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub weather_location: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub desktop_shortcut: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub auto_start: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub spotify_artwork_lookup: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub custom_accent_color: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub custom_background_color: Option<String>,
    /// Data-URL, wie bei Sidekick.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub custom_background_image: Option<String>,
    pub hidden_cards: Vec<String>,
    pub card_elements: BTreeMap<String, bool>,
    pub card_order: Vec<String>,
    pub card_slots: BTreeMap<String, usize>,
    pub card_sizes: BTreeMap<String, u8>,
    /// Von Hand verschoben: Karten rücken nicht mehr in Lücken nach.
    pub card_gaps_kept: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub clock_position_percent: Option<u32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub gpu_display_mode: Option<String>,
    pub browser_shortcuts: Vec<BrowserShortcut>,
    pub quick_app_favorites: Vec<String>,
    pub system_warnings: BTreeMap<String, WarningSetting>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub game_mode_enabled: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub game_mode_override: Option<bool>,
    pub layout_profiles: Vec<LayoutProfile>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub game_layout_profile: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub spotify_client_id: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub spotify_playlist_id: Option<String>,
    /// Die Balken für CPU, Arbeitsspeicher und Grafik gleiten zum neuen Messwert,
    /// statt zu springen. Ohne Angabe an, damit man es überhaupt bemerkt.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub smooth_bars: Option<bool>,
    /// Die Zeile mit der Vorlage und den Unterstützer-Links ist ausgeblendet.
    pub footer_hidden: bool,
    /// Die Claude-Karte wurde schon einmal eingeblendet oder mangels Claude Code versteckt.
    pub claude_card_offered: bool,
    pub onboarding_complete: bool,
    pub tutorial_complete: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub target_display: Option<TargetDisplay>,
    #[serde(flatten)]
    pub unknown: Map<String, Value>,
}

impl Preferences {
    pub fn is_english(&self) -> bool {
        self.language.as_deref() == Some("en")
    }

    pub fn is_light(&self) -> bool {
        self.appearance_mode.as_deref() == Some("light")
    }

    pub fn is_glass(&self) -> bool {
        self.design_system.as_deref() == Some("glass")
    }

    pub fn uses_classic_menu(&self) -> bool {
        self.right_menu_style.as_deref() == Some("classic")
    }

    pub fn font_name(&self) -> &str {
        self.font.as_deref().unwrap_or("Segoe UI")
    }

    pub fn font_size(&self) -> u32 {
        self.font_size.unwrap_or(DEFAULT_FONT_SIZE).clamp(MIN_FONT_SIZE, MAX_FONT_SIZE)
    }

    pub fn refresh_seconds(&self) -> u32 {
        self.sensor_refresh_seconds.unwrap_or(DEFAULT_REFRESH_SECONDS).clamp(MIN_REFRESH_SECONDS, MAX_REFRESH_SECONDS)
    }

    pub fn clock_position(&self) -> u32 {
        self.clock_position_percent.unwrap_or(DEFAULT_CLOCK_POSITION).clamp(MIN_CLOCK_POSITION, MAX_CLOCK_POSITION)
    }

    pub fn weather_city(&self) -> &str {
        self.weather_location.as_deref().unwrap_or("").trim()
    }

    pub fn is_card_hidden(&self, card: &str) -> bool {
        self.hidden_cards.iter().any(|hidden| hidden == card)
    }

    pub fn has_smooth_bars(&self) -> bool {
        self.smooth_bars.unwrap_or(true)
    }

    /// Einzelteile einer Kachel sind sichtbar, solange sie nicht abgewählt wurden.
    pub fn is_element_visible(&self, element: &str) -> bool {
        self.card_elements.get(element) != Some(&false)
    }
}

/// Liest und schreibt die Einstellungsdatei.
pub struct SettingsStore {
    path: PathBuf,
}

impl SettingsStore {
    pub fn new(data_directory: &Path) -> Self {
        Self { path: data_directory.join("einstellungen.json") }
    }

    pub fn load(&self) -> Preferences {
        let Ok(text) = std::fs::read_to_string(&self.path) else {
            return Preferences::first_start();
        };
        match serde_json::from_str(&text) {
            Ok(preferences) => preferences,
            Err(error) => {
                // Kaputte Datei aufheben statt sie beim nächsten Speichern zu überschreiben.
                let _ = std::fs::rename(&self.path, self.path.with_extension("defekt.json"));
                eprintln!("Einstellungen unlesbar, Standardwerte aktiv: {error}");
                Preferences::first_start()
            }
        }
    }

    /// Schreibt zuerst in eine Nebendatei, damit ein Absturz nichts zerstört.
    pub fn save(&self, preferences: &Preferences) -> std::io::Result<()> {
        if let Some(parent) = self.path.parent() {
            std::fs::create_dir_all(parent)?;
        }
        let temporary = self.path.with_extension("tmp");
        std::fs::write(&temporary, serde_json::to_vec_pretty(preferences)?)?;
        std::fs::rename(&temporary, &self.path)
    }
}

impl Preferences {
    /// Einstellungen beim ersten Start. `default` lässt dagegen alles offen und
    /// ergänzt, was in einer vorhandenen Datei fehlt.
    pub fn first_start() -> Self {
        // Die Karten füllen 5×4 Plätze. Die Claude-Karte steht am Ende, weil sie
        // ohne Claude Code wegfällt.
        let order = [
            Card::Cpu,
            Card::Memory,
            Card::Network,
            Card::Disk,
            Card::Gpu,
            Card::Game,
            Card::Weather,
            Card::Spotify,
            Card::Discord,
            Card::BrowserShortcuts,
            Card::QuickApps,
            Card::Batteries,
            Card::Audio,
            Card::Clipboard,
            Card::Claude,
            Card::System,
        ];
        Self {
            card_order: order.map(|card| card.key().to_string()).into(),
            card_sizes: [Card::Cpu, Card::Clipboard].map(|card| (card.key().to_string(), 2)).into(),
            hidden_cards: vec![Card::System.key().to_string()],
            ..Self::default()
        }
    }
}

pub fn export_json(preferences: &Preferences) -> String {
    let document = serde_json::json!({ "schema": 1, "preferences": preferences });
    serde_json::to_string_pretty(&document).unwrap_or_default()
}

/// Legt die importierten Schlüssel über die vorhandenen Einstellungen.
pub fn import_json(current: &Preferences, text: &str) -> Result<Preferences, String> {
    if text.len() as u64 > MAX_IMPORT_BYTES {
        return Err("Datei ist zu groß.".into());
    }
    let invalid = || "Ungültige Einstellungsdatei.".to_string();
    let document: Value = serde_json::from_str(text).map_err(|_| invalid())?;
    let imported = document.get("preferences").and_then(Value::as_object).ok_or_else(invalid)?;
    let mut merged = serde_json::to_value(current).map_err(|_| invalid())?;
    let target = merged.as_object_mut().ok_or_else(invalid)?;
    for (key, value) in imported {
        target.insert(key.clone(), value.clone());
    }
    serde_json::from_value(merged).map_err(|error| format!("Ungültige Einstellungsdatei: {error}"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_sidekick_export() {
        let text = r#"{"schema":1,"preferences":{"language":"en","fontSize":18,"hiddenCards":["cpu-card"],
            "cardSlots":{"gpu-card":3},"browserShortcuts":[{"title":"Y","url":"youtube.com"}],
            "systemWarnings":{"cpuLoad":{"enabled":false,"threshold":70}},"somethingNew":5}}"#;
        let preferences = import_json(&Preferences::default(), text).unwrap();
        assert!(preferences.is_english());
        assert_eq!(preferences.font_size(), 18);
        assert!(preferences.is_card_hidden("cpu-card"));
        assert_eq!(preferences.card_slots["gpu-card"], 3);
        assert_eq!(preferences.system_warnings["cpuLoad"].enabled, Some(false));
        assert_eq!(preferences.unknown["somethingNew"], 5);
    }

    #[test]
    fn rejects_broken_import() {
        assert!(import_json(&Preferences::default(), "[1]").is_err());
        assert!(import_json(&Preferences::default(), r#"{"preferences":[]}"#).is_err());
    }

    #[test]
    fn clamps_out_of_range_values() {
        let preferences = Preferences {
            font_size: Some(99),
            sensor_refresh_seconds: Some(0),
            clock_position_percent: Some(1),
            ..Preferences::default()
        };
        assert_eq!(preferences.font_size(), MAX_FONT_SIZE);
        assert_eq!(preferences.refresh_seconds(), MIN_REFRESH_SECONDS);
        assert_eq!(preferences.clock_position(), MIN_CLOCK_POSITION);
    }

    #[test]
    fn save_and_load_round_trip() {
        let directory = std::env::temp_dir().join(format!("dashboard-test-{}", std::process::id()));
        let store = SettingsStore::new(&directory);
        let preferences = Preferences { theme: Some("lavender".into()), ..Preferences::default() };
        store.save(&preferences).unwrap();
        assert_eq!(store.load().theme.as_deref(), Some("lavender"));
        std::fs::remove_dir_all(directory).unwrap();
    }
}
