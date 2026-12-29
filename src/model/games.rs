//! Regeln der Spielerkennung und der Fenstertitel von Spotify und Discord.

/// Teile von Prozessnamen, die nie ein Spiel sind (Launcher, Eingabedienste).
const IGNORED_PROCESSES: &[&str] = &[
    "gameinputredistservice",
    "gameinputsvc",
    "gameinput",
    "steam.exe",
    "steamwebhelper.exe",
    "epicgameslauncher.exe",
    "galaxyclient.exe",
    "eadesktop.exe",
    "origin.exe",
    "ubisoftconnect.exe",
    "battle.net.exe",
    "riotclientservices.exe",
];

/// (Teil des vereinfachten Prozessnamens, Anzeigename). Die erste Übereinstimmung zählt.
const KNOWN_GAMES: &[(&str, &str)] = &[
    ("fortnite", "Fortnite"),
    ("valorant", "VALORANT"),
    ("league", "League of Legends"),
    ("minecraft", "Minecraft"),
    ("cs2", "Counter-Strike 2"),
    ("counterstrike", "Counter-Strike"),
    ("dota", "Dota 2"),
    ("eldenring", "ELDEN RING"),
    ("cyberpunk", "Cyberpunk 2077"),
    ("overwatch2", "Overwatch 2"),
    ("overwatch", "Overwatch"),
    ("r5apex", "APEX Legends"),
    ("apex", "APEX Legends"),
    ("rocketleague", "Rocket League"),
    ("genshin", "Genshin Impact"),
    ("grandtheftauto", "Grand Theft Auto"),
    ("gta", "Grand Theft Auto"),
    ("battlefield", "Battlefield"),
    ("rainbowsix", "Rainbow Six"),
    ("r6", "Rainbow Six"),
    ("warzone", "Call of Duty: Warzone"),
    ("callofduty", "Call of Duty"),
    ("modernwarfare", "Call of Duty"),
    ("destiny2", "Destiny 2"),
    ("warframe", "Warframe"),
    ("robloxplayerbeta", "Roblox"),
    ("baldursgate3", "Baldur's Gate 3"),
    ("hogwartslegacy", "Hogwarts Legacy"),
    ("thefinals", "THE FINALS"),
    ("helldivers2", "HELLDIVERS 2"),
    ("palworld", "Palworld"),
    ("forzahorizon", "Forza Horizon"),
];

const GAME_FOLDERS: &[&str] = &[
    "\\steamapps\\common\\",
    "\\epic games\\",
    "\\ea games\\",
    "\\ubisoft game launcher\\games\\",
    "\\battle.net\\",
    "\\riot games\\",
    "\\gog galaxy\\games\\",
    "\\xboxgames\\",
    "\\microsoft games\\",
    "\\games\\",
    "\\gaming\\",
];

/// Nur Kleinbuchstaben und Ziffern.
pub fn simplified(name: &str) -> String {
    name.chars().filter(char::is_ascii_alphanumeric).map(|c| c.to_ascii_lowercase()).collect()
}

fn known_name(process_name: &str) -> Option<&'static str> {
    let simple = simplified(process_name.trim_end_matches(".exe").trim_end_matches(".EXE"));
    KNOWN_GAMES.iter().find(|(part, _)| simple.contains(part)).map(|&(_, name)| name)
}

/// Entscheidet, ob das Vordergrundfenster ein Spiel ist, und liefert dessen Namen.
/// `library_name` ist der Treffer aus der Spielebibliothek, falls vorhanden.
pub fn detect_game(process_name: &str, path: &str, window_title: &str, library_name: Option<&str>) -> Option<String> {
    let process = process_name.to_lowercase();
    if process.is_empty() {
        return None;
    }
    if library_name.is_none() {
        if IGNORED_PROCESSES.iter().any(|ignored| process.contains(ignored)) {
            return None;
        }
        let path = path.to_lowercase();
        if known_name(&process).is_none() && !GAME_FOLDERS.iter().any(|folder| path.contains(folder)) {
            return None;
        }
    }
    let name = library_name
        .or_else(|| known_name(&process))
        .map(str::to_string)
        .or_else(|| Some(window_title.trim().to_string()).filter(|title| !title.is_empty()))
        .unwrap_or_else(|| process_name.trim_end_matches(".exe").to_string());
    Some(name)
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct SpotifyTrack {
    pub title: String,
    pub artist: String,
}

/// Spotify zeigt beim Abspielen "Interpret - Titel" als Fenstertitel.
pub fn spotify_track(window_title: &str) -> SpotifyTrack {
    let mut title = window_title.trim();
    for suffix in [" - Spotify Premium", " - Spotify Free", " - Spotify", " – Spotify", " — Spotify"] {
        if let Some(stripped) = title.strip_suffix(suffix) {
            title = stripped.trim();
        }
    }
    let split = [" - ", " – ", " — "]
        .iter()
        .filter_map(|separator| title.find(separator).map(|at| (at, separator.len())))
        .min();
    match split {
        Some((at, length)) => {
            SpotifyTrack { artist: title[..at].trim().to_string(), title: title[at + length..].trim().to_string() }
        }
        None if title.is_empty() || title.eq_ignore_ascii_case("spotify") || title.starts_with("Spotify ") => {
            SpotifyTrack { title: "Spotify geöffnet".into(), artist: String::new() }
        }
        None => SpotifyTrack { title: title.to_string(), artist: String::new() },
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn detects_games_by_name_folder_and_library() {
        assert_eq!(detect_game("cs2.exe", "", "", None).as_deref(), Some("Counter-Strike 2"));
        assert_eq!(detect_game("Overwatch2.exe", "", "", None).as_deref(), Some("Overwatch 2"));
        assert_eq!(
            detect_game("foo.exe", r"D:\Steam\steamapps\common\Foo\foo.exe", "Foo 3", None).as_deref(),
            Some("Foo 3")
        );
        assert_eq!(detect_game("x.exe", "", "", Some("Mein Spiel")).as_deref(), Some("Mein Spiel"));
        assert_eq!(detect_game("notepad.exe", r"C:\Windows\notepad.exe", "Editor", None), None);
        assert_eq!(detect_game("steam.exe", r"D:\games\steam.exe", "Steam", None), None);
    }

    #[test]
    fn splits_spotify_titles() {
        let track = spotify_track("Calvin Harris - Feel So Close - Radio Edit");
        assert_eq!(track.artist, "Calvin Harris");
        assert_eq!(track.title, "Feel So Close - Radio Edit");
        assert_eq!(spotify_track("Spotify Premium").title, "Spotify geöffnet");
    }
}
