//! Die 16 Kacheln und ihre einzeln abschaltbaren Teile.

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Card {
    Cpu,
    Memory,
    Network,
    Gpu,
    Game,
    Spotify,
    Discord,
    System,
    Disk,
    BrowserShortcuts,
    QuickApps,
    Weather,
    Audio,
    Batteries,
    Clipboard,
    Claude,
}

impl Card {
    /// Reihenfolge ohne eigene Anordnung.
    pub const ALL: [Card; 16] = [
        Card::Cpu,
        Card::Memory,
        Card::Network,
        Card::Gpu,
        Card::Game,
        Card::Spotify,
        Card::Discord,
        Card::Claude,
        Card::System,
        Card::Disk,
        Card::BrowserShortcuts,
        Card::QuickApps,
        Card::Weather,
        Card::Audio,
        Card::Batteries,
        Card::Clipboard,
    ];

    /// Schlüssel in den Einstellungen (bis auf die Claude-Karte identisch zu Sidekick).
    pub fn key(self) -> &'static str {
        match self {
            Card::Cpu => "cpu-card",
            Card::Memory => "memory-card",
            Card::Network => "network-card",
            Card::Gpu => "gpu-card",
            Card::Game => "game-card",
            Card::Spotify => "spotify-card",
            Card::Discord => "discord-card",
            Card::System => "system-card",
            Card::Disk => "disk-card",
            Card::BrowserShortcuts => "browser-shortcuts-card",
            Card::QuickApps => "quick-apps-card",
            Card::Weather => "weather-card",
            Card::Audio => "audio-card",
            Card::Batteries => "battery-devices-card",
            Card::Clipboard => "clipboard-card",
            Card::Claude => "claude-card",
        }
    }

    pub fn from_key(key: &str) -> Option<Card> {
        Card::ALL.into_iter().find(|card| card.key() == key)
    }

    pub fn title(self) -> &'static str {
        match self {
            Card::Cpu => "CPU",
            Card::Memory => "Arbeitsspeicher",
            Card::Network => "Netzwerk",
            Card::Gpu => "Grafik",
            Card::Game => "Aktives Spiel",
            Card::Spotify => "Spotify",
            Card::Discord => "Discord",
            Card::System => "System",
            Card::Disk => "Speicher",
            Card::BrowserShortcuts => "Browser-Shortcuts",
            Card::QuickApps => "App-Schnellstarter",
            Card::Weather => "Wetter",
            Card::Audio => "Audio",
            Card::Batteries => "Geräteakkus",
            Card::Clipboard => "Zwischenablage",
            Card::Claude => "Claude-Limits",
        }
    }

    /// Diese Karten sind immer zwei Rasterplätze breit.
    pub fn is_always_wide(self) -> bool {
        matches!(self, Card::Gpu | Card::Game | Card::System | Card::Audio)
    }

    /// Einzelteile als (Schlüssel, Bezeichnung).
    pub fn elements(self) -> &'static [(&'static str, &'static str)] {
        match self {
            Card::Cpu => &[
                ("cpu-meter", "Auslastung"),
                ("cpu-name", "Prozessorname"),
                ("cpu-cores", "Kern-Auslastung"),
                ("cpu-temperature", "Temperatur"),
                ("cpu-apps", "Apps mit der höchsten Last (breite Karte)"),
            ],
            Card::Memory => &[
                ("memory-meter", "Auslastung"),
                ("memory-detail", "Belegung"),
                ("memory-free", "Verfügbarer Speicher"),
            ],
            Card::Network => &[
                ("network-rates", "Empfang und Versand"),
                ("network-connection", "Verbindungsdetails"),
                ("network-apps", "Apps mit dem meisten Verkehr"),
            ],
            Card::Gpu => &[
                ("gpu-meter", "Auslastung"),
                ("gpu-name", "Grafikkartenname"),
                ("gpu-temperature", "Temperatur"),
                ("gpu-vram-used", "VRAM genutzt"),
                ("gpu-vram-total", "VRAM gesamt"),
                ("gpu-clocks", "Taktrate"),
            ],
            Card::Weather => &[
                ("weather-main", "Aktuelles Wetter"),
                ("weather-city", "Ort und Meldung"),
                ("weather-details", "Temperaturbereich und Wind"),
            ],
            Card::Game => {
                &[("active-game", "Aktives Spiel"), ("game-library", "Spielebibliothek"), ("launchers", "Launcher")]
            }
            Card::Spotify => &[("spotify-track", "Titel und Interpret"), ("spotify-controls", "Steuerung")],
            Card::Discord => &[("discord-profile", "Profil und Status"), ("discord-actions", "Steuerung")],
            Card::System => &[("system-details", "Systeminformationen")],
            Card::Disk => &[("disk-details", "Laufwerke")],
            Card::BrowserShortcuts => &[("browser-links", "Webseiten")],
            Card::QuickApps => &[("quick-apps", "App-Kacheln")],
            Card::Batteries => &[("battery-devices", "Geräte und Akkustände")],
            Card::Clipboard => &[("clipboard-history", "Kopierte Texte"), ("clipboard-privacy", "Datenschutzhinweis")],
            Card::Claude => &[
                ("claude-session", "5-Stunden-Limit"),
                ("claude-week", "Wochenlimit"),
                ("claude-models", "Wochenlimit einzelner Modelle"),
            ],
            Card::Audio => {
                &[("audio-output", "Ausgabe"), ("audio-input", "Mikrofon"), ("audio-devices", "Geräteauswahl")]
            }
        }
    }
}

/// Gespeicherte Reihenfolge, ergänzt um fehlende Karten.
pub fn ordered_cards(stored_order: &[String]) -> Vec<Card> {
    let mut order: Vec<Card> = Vec::with_capacity(Card::ALL.len());
    let stored = stored_order.iter().filter_map(|key| Card::from_key(key));
    for card in stored.chain(Card::ALL) {
        if !order.contains(&card) {
            order.push(card);
        }
    }
    order
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn order_is_complete_and_free_of_duplicates() {
        let stored = vec!["disk-card".into(), "unknown".into(), "disk-card".into(), "cpu-card".into()];
        let order = ordered_cards(&stored);
        assert_eq!(order.len(), Card::ALL.len());
        assert_eq!(&order[..3], &[Card::Disk, Card::Cpu, Card::Memory]);
    }
}
