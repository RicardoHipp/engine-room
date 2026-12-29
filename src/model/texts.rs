//! Übersetzung. Die Oberfläche ist auf Deutsch geschrieben; der deutsche Text
//! ist zugleich der Schlüssel für die englische Fassung.

use std::collections::HashMap;
use std::sync::OnceLock;

fn english() -> &'static HashMap<String, String> {
    static TABLE: OnceLock<HashMap<String, String>> = OnceLock::new();
    TABLE.get_or_init(|| {
        let mut table: HashMap<String, String> =
            serde_json::from_str(include_str!("../../assets/lang_en.json")).unwrap_or_default();
        let additions: HashMap<String, String> =
            serde_json::from_str(include_str!("../../assets/lang_en_zusatz.json")).unwrap_or_default();
        table.extend(additions);
        table
    })
}

fn translate_message(german: &str) -> Option<String> {
    if let Some(text) = english().get(german) {
        return Some(text.clone());
    }
    english().iter().find_map(|(template, translation)| {
        let (start, end) = template.split_once("{}")?;
        // Zu kurze oder mehrteilige Vorlagen passen auf alles Mögliche.
        if start.chars().count() < 4 || end.contains("{}") {
            return None;
        }
        let value = german.strip_prefix(start)?.strip_suffix(end)?;
        Some(translation.replacen("{}", value, 1))
    })
}

/// Alles, was in den Tests ohne englische Fassung angezeigt wurde.
#[cfg(test)]
pub static MISSING: std::sync::Mutex<std::collections::BTreeSet<String>> =
    std::sync::Mutex::new(std::collections::BTreeSet::new());

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Language {
    pub english: bool,
}

impl Language {
    /// Übersetzt einen festen Text.
    pub fn t(self, german: &str) -> &str {
        if !self.english {
            return german;
        }
        let translation = english().get(german);
        #[cfg(test)]
        if translation.is_none() {
            MISSING.lock().unwrap().insert(german.to_string());
        }
        translation.map_or(german, String::as_str)
    }

    /// Übersetzt eine Fehlermeldung aus den Diensten. Sie darf auf eine Vorlage
    /// mit einem `{}` passen; nach ": " folgende Einzelheiten bleiben, wie sie sind.
    pub fn error(self, german: &str) -> String {
        if !self.english {
            return german.to_string();
        }
        if let Some(text) = translate_message(german) {
            return text;
        }
        match german.split_once(": ") {
            Some((head, detail)) => {
                format!("{}: {detail}", translate_message(head).unwrap_or_else(|| head.to_string()))
            }
            None => german.to_string(),
        }
    }

    /// Übersetzt eine Vorlage und setzt die Werte für `{}` der Reihe nach ein.
    pub fn f(self, german: &str, values: &[&dyn std::fmt::Display]) -> String {
        let mut parts = self.t(german).split("{}");
        let mut result = parts.next().unwrap_or_default().to_string();
        for (index, part) in parts.enumerate() {
            if let Some(value) = values.get(index) {
                result.push_str(&value.to_string());
            }
            result.push_str(part);
        }
        result
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn translates_and_fills_placeholders() {
        let german = Language { english: false };
        let english = Language { english: true };
        assert_eq!(german.t("Einstellungen"), "Einstellungen");
        assert_eq!(english.t("Einstellungen"), "Settings");
        assert_eq!(german.f("{} von {}", &[&1, &2]), "1 von 2");
        assert_eq!(english.error("Verbindung fehlgeschlagen: x: y"), "Connection failed: x: y");
        assert_eq!(english.error("Spotify antwortet mit 403: nein"), "Spotify answers with 403: nein");
        assert_eq!(
            english.error("Kein API-Key für Claude gespeichert. Trage einen Key in den SideBot-Einstellungen ein."),
            "No API key stored for Claude. Enter a key in the SideBot settings."
        );
        assert_eq!(english.error("Für „Xy“ wurde kein Ort gefunden."), "No location was found for “Xy”.");
        assert_eq!(english.error("Unbekannt"), "Unbekannt");
    }

    /// Jeder Text, der im Quelltext über `.t("…")` oder `.f("…")` läuft, braucht
    /// eine englische Fassung.
    #[test]
    fn every_ui_text_has_an_english_version() {
        let pattern = regex::Regex::new(r#"\.(?:t|f)\(\s*"((?:[^"\\]|\\.)*)""#).unwrap();
        let mut missing = Vec::new();
        let mut folders = vec![std::path::PathBuf::from(concat!(env!("CARGO_MANIFEST_DIR"), "/src"))];
        while let Some(folder) = folders.pop() {
            for entry in std::fs::read_dir(folder).unwrap() {
                let path = entry.unwrap().path();
                if path.is_dir() {
                    folders.push(path);
                } else if !path.ends_with("texts.rs") {
                    let source = std::fs::read_to_string(&path).unwrap();
                    for found in pattern.captures_iter(&source) {
                        let text = found[1].replace("\\\"", "\"").replace("\\n", "\n");
                        if !english().contains_key(&text) {
                            missing.push(text);
                        }
                    }
                }
            }
        }
        missing.sort();
        missing.dedup();
        assert!(missing.is_empty(), "ohne Übersetzung:\n{}", missing.join("\n"));
    }
}
