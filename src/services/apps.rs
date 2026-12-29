//! Startmenü: Einträge für Schnellstarter und App-Favoriten sowie die bekannten
//! Spiele-Launcher.

use sha2::{Digest, Sha256};

use crate::model::games::simplified;
use crate::platform::shortcuts::Shortcut;

#[derive(Clone, Debug, PartialEq)]
pub struct LaunchItem {
    /// Wie bei Sidekick: Hash des Verknüpfungspfads, damit importierte
    /// Favoriten weiter passen.
    pub id: String,
    pub name: String,
    pub path: std::path::PathBuf,
    pub target: String,
    pub icon_location: String,
    pub is_app: bool,
}

pub fn path_hash(path: &std::path::Path, hex_digits: usize) -> String {
    let digest = Sha256::digest(path.to_string_lossy().to_lowercase().as_bytes());
    let mut hex: String = digest.iter().map(|byte| format!("{byte:02x}")).collect();
    hex.truncate(hex_digits);
    hex
}

pub fn launch_items(shortcuts: &[Shortcut]) -> Vec<LaunchItem> {
    let mut seen = std::collections::HashSet::new();
    let mut items: Vec<LaunchItem> = shortcuts
        .iter()
        .filter(|s| !s.target.is_empty())
        .filter(|s| !["uninstall", "deinstall", "readme", "manual", "help"].contains(&s.name.to_lowercase().as_str()))
        .filter(|s| seen.insert(s.path.to_string_lossy().to_lowercase()))
        .map(|s| LaunchItem {
            id: path_hash(&s.path, 24),
            name: s.name.trim().chars().take(100).collect(),
            path: s.path.clone(),
            target: s.target.clone(),
            icon_location: s.icon_location.clone(),
            is_app: s.target.to_lowercase().ends_with(".exe"),
        })
        .collect();
    items.sort_by_key(|item| sort_key(&item.name));
    items
}

/// Sortierung ohne Groß-/Kleinschreibung, Umlaute wie ihre Grundbuchstaben.
pub fn sort_key(name: &str) -> String {
    name.to_lowercase().replace('ä', "a").replace('ö', "o").replace('ü', "u").replace('ß', "ss")
}

/// (Schlüssel, Anzeigename, Namen der Verknüpfung)
const LAUNCHERS: &[(&str, &str, &[&str])] = &[
    ("steam", "Steam", &["steam", "steamclient", "steam64bit"]),
    ("epic", "Epic Games Launcher", &["epicgameslauncher", "epicgames", "epiclauncher", "epicgamesstore"]),
    ("ea", "EA app", &["ea", "eaapp", "eadesktop", "origin", "eaappbeta"]),
    ("ubisoft", "Ubisoft Connect", &["ubisoftconnect", "ubisoftgamelauncher", "uplay"]),
    ("battlenet", "Battle.net", &["battlenet", "blizzardbattlenet"]),
    ("riot", "Riot Client", &["riotclient", "riotgames", "riotclientservices"]),
    ("gog", "GOG Galaxy", &["goggalaxy", "goggalaxy20"]),
    ("xbox", "Xbox", &["xbox", "xboxapp"]),
    ("rockstar", "Rockstar Games Launcher", &["rockstargameslauncher", "rockstargames"]),
    ("amazon", "Amazon Games", &["amazongames", "amazongamesapp"]),
];

#[derive(Clone, Debug)]
pub struct Launcher {
    pub name: &'static str,
    pub item: LaunchItem,
}

pub fn launchers(items: &[LaunchItem]) -> Vec<Launcher> {
    LAUNCHERS
        .iter()
        .filter_map(|&(_, name, aliases)| {
            let item = aliases.iter().find_map(|alias| items.iter().find(|item| simplified(&item.name) == *alias))?;
            Some(Launcher { name, item: item.clone() })
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn shortcut(name: &str, target: &str) -> Shortcut {
        Shortcut {
            name: name.into(),
            path: format!(r"C:\Menu\{name}.lnk").into(),
            target: target.into(),
            ..Default::default()
        }
    }

    #[test]
    fn builds_sorted_items_and_finds_launchers() {
        let items = launch_items(&[
            shortcut("Zed", r"C:\zed.exe"),
            shortcut("Uninstall", r"C:\u.exe"),
            shortcut("Ärger", r"C:\doc.pdf"),
            shortcut("Steam", r"C:\steam.exe"),
            shortcut("Leer", ""),
        ]);
        let names: Vec<_> = items.iter().map(|i| i.name.as_str()).collect();
        assert_eq!(names, ["Ärger", "Steam", "Zed"]);
        assert!(!items[0].is_app);
        assert_eq!(launchers(&items).len(), 1);
    }

    /// Referenzwert aus Node: sha256("c:\menu\zed.lnk"), gekürzt.
    #[test]
    fn ids_match_sidekick() {
        let id = path_hash(std::path::Path::new(r"C:\Menu\Zed.lnk"), 24);
        assert_eq!(id, "def8d9ff8b52a9529707d375");
    }
}
