//! Spielebibliothek: Startmenü, Steam und Epic Games.

use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::sync::LazyLock;

use regex::Regex;
use serde_json::Value;

use super::apps::{path_hash, sort_key};
use crate::model::games::simplified;
use crate::platform::registry::{self, Root};
use crate::platform::shortcuts::Shortcut;

#[derive(Clone, Debug, PartialEq)]
pub struct LibraryGame {
    pub id: String,
    pub name: String,
    /// "steam", "epic", "gog" …
    pub launcher: &'static str,
    /// Verknüpfung oder Protokoll-Adresse zum Starten.
    pub launch_target: String,
    /// Kleingeschriebene Programmnamen zum Wiedererkennen im Vordergrund.
    pub process_names: Vec<String>,
    pub icon: Option<PathBuf>,
}

impl LibraryGame {
    pub fn launcher_name(&self) -> &'static str {
        match self.launcher {
            "steam" => "Steam",
            "epic" => "Epic Games",
            "gog" => "GOG Galaxy",
            "ea" => "EA app",
            "ubisoft" => "Ubisoft Connect",
            "battlenet" => "Battle.net",
            "xbox" => "Xbox",
            "riot" => "Riot Games",
            _ => "Windows",
        }
    }

    pub fn badge(&self) -> &'static str {
        match self.launcher {
            "steam" => "S",
            "epic" => "EPIC",
            "gog" => "GOG",
            "ea" => "EA",
            "ubisoft" => "U",
            "battlenet" => "B",
            "xbox" => "X",
            "riot" => "R",
            "itch" => "itch",
            _ => "•",
        }
    }
}

macro_rules! pattern {
    ($name:ident, $text:expr) => {
        static $name: LazyLock<Regex> = LazyLock::new(|| Regex::new($text).expect("gültiger Ausdruck"));
    };
}

pattern!(
    LAUNCHER_PROGRAM,
    r"(?i)^(steam|steamwebhelper|epicgameslauncher|galaxyclient|eadesktop|origin|ubisoftconnect|battle\.net|riotclientservices)\.exe$"
);
pattern!(
    HELPER_PROGRAM,
    r"(?i)unins|setup|install|crash|report|launcher|updater|redistributable|anti.?cheat|benchmark"
);
pattern!(HELPER_FOLDER, r"(?i)^(redist|redistributables|support|_commonredist|easyanticheat|battleye)$");
pattern!(IGNORED_STEAM_APP, r"(?i)steamworks common redistributables|proton|dedicated server");
pattern!(
    IGNORED_SHORTCUT,
    r"(?i)^(uninstall|deinstall|readme|manual|steam|epic games launcher|gog galaxy|ea app|ubisoft connect|battle\.net|riot client|xbox)$"
);
pattern!(
    GAME_PROTOCOL,
    r"(?i)steam://rungameid/\d+|com\.epicgames\.launcher://apps/|uplay://launch/|origin2?://launchgame|goggalaxy://opengameview|--launch-product="
);
pattern!(
    LAUNCHER_TARGET,
    r"(?i)(steam|epicgameslauncher|galaxyclient|eadesktop|origin|ubisoftconnect|battle\.net|riotclientservices)\.exe"
);
pattern!(LAUNCH_ARGUMENT, r"(?i)launch|runGame|gameId|offerIds|product");
pattern!(
    GAME_FOLDER,
    r"(?i)steamapps[\\/]common|epic games|gog galaxy[\\/]games|ubisoft game launcher[\\/]games|ea games|battle\.net[\\/]|riot games[\\/]|xboxgames[\\/]|microsoft games[\\/]"
);
pattern!(GAME_MENU_FOLDER, r"(?i)(^|[\\/])(games|gaming)([\\/]|$)");
pattern!(STEAM_ID, r"(?i)steam://rungameid/(\d+)");
pattern!(EPIC_ID, r"(?i)com\.epicgames\.launcher://apps/([^?&/]+)");
pattern!(VDF_PATH, r#"(?i)"path"\s+"((?:\\.|[^"])*)""#);

/// Reihenfolge ist wichtig: der erste Treffer zählt.
static LAUNCHER_PATTERNS: LazyLock<Vec<(&'static str, Regex)>> = LazyLock::new(|| {
    [
        ("steam", r"steam://|steamapps[\\/]common|\\steam(?:\.exe|\\)"),
        ("epic", r"com\.epicgames\.launcher|epicgameslauncher|epic games"),
        ("gog", r"goggalaxy|gog\.com|gog galaxy"),
        ("ea", r"eadesktop|ea app|origin2?:/|\\ea games"),
        ("ubisoft", r"ubisoftconnect|uplay|ubisoft game launcher"),
        ("battlenet", r"battle\.net|blizzard|--exec=launch"),
        ("xbox", r"xbox|appsfolder|microsoft games"),
        ("riot", r"riotclient|riot games"),
        ("itch", r"itch\.io|itch app"),
    ]
    .into_iter()
    .map(|(name, text)| (name, Regex::new(&format!("(?i){text}")).expect("gültiger Ausdruck")))
    .collect()
});

/// Sammelt Spiele ohne Doppelte (gleiche Kennung oder gleicher Name).
#[derive(Default)]
struct Collection {
    games: Vec<LibraryGame>,
    ids: HashSet<String>,
    names: HashSet<String>,
}

impl Collection {
    fn add(&mut self, game: LibraryGame) {
        let key = simplified(&game.name);
        if key.is_empty() || self.ids.contains(&game.id) || self.names.contains(&key) {
            return;
        }
        self.ids.insert(game.id.clone());
        self.names.insert(key);
        self.games.push(game);
    }
}

pub fn scan(shortcuts: &[Shortcut]) -> Vec<LibraryGame> {
    let mut collection = Collection::default();
    for shortcut in shortcuts {
        if let Some(game) = game_from_shortcut(shortcut) {
            collection.add(game);
        }
    }
    for library in steam_libraries(&steam_roots()) {
        scan_steam_library(&library, &mut collection);
    }
    let program_data = std::env::var("ProgramData").unwrap_or_else(|_| r"C:\ProgramData".into());
    scan_epic(&Path::new(&program_data).join(r"Epic\EpicGamesLauncher\Data\Manifests"), &mut collection);
    collection.games.sort_by_key(|game| sort_key(&game.name));
    collection.games
}

fn game_from_shortcut(shortcut: &Shortcut) -> Option<LibraryGame> {
    if shortcut.target.is_empty() || IGNORED_SHORTCUT.is_match(&shortcut.name) {
        return None;
    }
    let path = shortcut.path.to_string_lossy();
    let source = format!("{} {} {path}", shortcut.target, shortcut.arguments);
    let launcher = LAUNCHER_PATTERNS.iter().find(|(_, pattern)| pattern.is_match(&source))?.0;
    if !looks_like_game(shortcut, &source, launcher) {
        return None;
    }
    let capture = |pattern: &Regex| pattern.captures(&source).map(|found| found[1].to_string());
    let id = match (capture(&STEAM_ID), capture(&EPIC_ID)) {
        (Some(app), _) => format!("steam:{app}"),
        (None, Some(app)) => format!("epic:{}", percent_decode(&app)),
        (None, None) => format!("shortcut:{}", path_hash(&shortcut.path, 20)),
    };
    let program = file_name(&shortcut.target);
    let is_program = program.ends_with(".exe");
    Some(LibraryGame {
        id,
        name: shortcut.name.clone(),
        launcher,
        launch_target: path.into_owned(),
        icon: Some(if is_program { shortcut.target.clone().into() } else { shortcut.path.clone() }),
        process_names: if is_program && !LAUNCHER_PROGRAM.is_match(&program) { vec![program] } else { Vec::new() },
    })
}

fn looks_like_game(shortcut: &Shortcut, source: &str, launcher: &str) -> bool {
    if GAME_PROTOCOL.is_match(source) {
        true
    } else if LAUNCHER_TARGET.is_match(&shortcut.target) {
        LAUNCH_ARGUMENT.is_match(&shortcut.arguments)
    } else if source.to_lowercase().contains("appsfolder") {
        launcher == "xbox"
    } else {
        GAME_FOLDER.is_match(source) || GAME_MENU_FOLDER.is_match(&shortcut.path.to_string_lossy())
    }
}

fn percent_decode(text: &str) -> String {
    url::form_urlencoded::parse(format!("x={}", text.replace('+', "%2B")).as_bytes())
        .next()
        .map(|(_, value)| value.into_owned())
        .unwrap_or_default()
}

fn file_name(path: &str) -> String {
    path.rsplit(['\\', '/']).next().unwrap_or_default().to_lowercase()
}

fn steam_roots() -> Vec<PathBuf> {
    let registered = [
        (Root::CurrentUser, r"Software\Valve\Steam", "SteamPath"),
        (Root::LocalMachine, r"SOFTWARE\WOW6432Node\Valve\Steam", "InstallPath"),
        (Root::LocalMachine, r"SOFTWARE\Valve\Steam", "InstallPath"),
    ]
    .into_iter()
    .filter_map(|(root, key, name)| registry::read_string(root, key, name))
    .map(|path| PathBuf::from(path.replace('/', "\\")));
    let defaults = ["ProgramFiles(x86)", "ProgramFiles"]
        .into_iter()
        .filter_map(std::env::var_os)
        .map(|folder| PathBuf::from(folder).join("Steam"));
    registered.chain(defaults).collect()
}

/// Steam-Ordner und die in `libraryfolders.vdf` eingetragenen Bibliotheken.
fn steam_libraries(roots: &[PathBuf]) -> Vec<PathBuf> {
    let mut seen = HashSet::new();
    let mut libraries = Vec::new();
    let mut add = |path: PathBuf| {
        if seen.insert(path.to_string_lossy().to_lowercase()) {
            libraries.push(path);
        }
    };
    for root in roots {
        add(root.clone());
        let list = std::fs::read_to_string(root.join(r"steamapps\libraryfolders.vdf")).unwrap_or_default();
        for found in VDF_PATH.captures_iter(&list) {
            add(PathBuf::from(found[1].replace(r"\\", r"\")));
        }
    }
    libraries
}

/// Erster Wert zu `key` in Valves Textformat.
fn vdf_value(content: &str, key: &str) -> Option<String> {
    let pattern = Regex::new(&format!(r#"(?i)"{}"\s+"((?:\\.|[^"])*)""#, regex::escape(key))).ok()?;
    let value = pattern.captures(content)?[1].replace(r"\\", r"\").replace(r#"\""#, "\"");
    (!value.is_empty()).then_some(value)
}

fn scan_steam_library(library: &Path, collection: &mut Collection) {
    let steam_apps = library.join("steamapps");
    for entry in std::fs::read_dir(&steam_apps).into_iter().flatten().flatten() {
        let file = entry.file_name().to_string_lossy().to_lowercase();
        if !file.starts_with("appmanifest_") || !file.ends_with(".acf") {
            continue;
        }
        let Ok(content) = std::fs::read_to_string(entry.path()) else { continue };
        let (Some(app_id), Some(name)) = (vdf_value(&content, "appid"), vdf_value(&content, "name")) else {
            continue;
        };
        if IGNORED_STEAM_APP.is_match(&name) || !app_id.bytes().all(|b| b.is_ascii_digit()) {
            continue;
        }
        let programs = vdf_value(&content, "installdir")
            .map(|folder| find_programs(&steam_apps.join("common").join(folder), 0))
            .unwrap_or_default();
        collection.add(LibraryGame {
            id: format!("steam:{app_id}"),
            icon: best_icon(&programs, &name),
            launcher: "steam",
            launch_target: format!("steam://rungameid/{app_id}"),
            process_names: process_names(&programs),
            name,
        });
    }
}

/// Programme im Spielordner und eine Ebene darunter, ohne Hilfsprogramme.
fn find_programs(folder: &Path, depth: usize) -> Vec<PathBuf> {
    let mut programs = Vec::new();
    for entry in std::fs::read_dir(folder).into_iter().flatten().flatten() {
        let name = entry.file_name().to_string_lossy().into_owned();
        let path = entry.path();
        if path.is_dir() {
            if depth < 1 && !HELPER_FOLDER.is_match(&name) {
                programs.extend(find_programs(&path, depth + 1));
            }
        } else if name.to_lowercase().ends_with(".exe")
            && !LAUNCHER_PROGRAM.is_match(&name)
            && !HELPER_PROGRAM.is_match(&name)
        {
            programs.push(path);
        }
    }
    programs
}

fn process_names(programs: &[PathBuf]) -> Vec<String> {
    let mut names: Vec<String> = programs.iter().map(|path| file_name(&path.to_string_lossy())).collect();
    names.sort();
    names.dedup();
    names
}

/// Bevorzugt das Programm, das wie das Spiel heißt.
fn best_icon(programs: &[PathBuf], game_name: &str) -> Option<PathBuf> {
    let wanted = simplified(game_name);
    let stem = |path: &PathBuf| simplified(&path.file_stem().unwrap_or_default().to_string_lossy());
    programs
        .iter()
        .find(|path| stem(path) == wanted)
        .or_else(|| programs.iter().find(|path| stem(path).contains(&wanted)))
        .or_else(|| programs.first())
        .cloned()
}

fn scan_epic(manifests: &Path, collection: &mut Collection) {
    for entry in std::fs::read_dir(manifests).into_iter().flatten().flatten() {
        if !entry.file_name().to_string_lossy().to_lowercase().ends_with(".item") {
            continue;
        }
        // Eine beschädigte Datei darf die übrigen Spiele nicht verhindern.
        let Some(manifest) =
            std::fs::read(entry.path()).ok().and_then(|bytes| serde_json::from_slice::<Value>(&bytes).ok())
        else {
            continue;
        };
        if let Some(game) = game_from_epic_manifest(&manifest) {
            collection.add(game);
        }
    }
}

fn game_from_epic_manifest(manifest: &Value) -> Option<LibraryGame> {
    let text = |key: &str| manifest[key].as_str().filter(|value| !value.is_empty());
    let (name, app_name) = (text("DisplayName")?, text("AppName")?);
    if manifest["bIsApplication"] == Value::Bool(false) || text("MainGameAppName").is_some() {
        return None;
    }
    let folder = text("InstallLocation").map(PathBuf::from);
    let program = folder.as_ref().zip(text("LaunchExecutable")).map(|(folder, file)| folder.join(file));
    let programs = folder.map(|folder| find_programs(&folder, 0)).unwrap_or_default();
    let mut names = process_names(&programs);
    if let Some(program) = &program {
        let file = file_name(&program.to_string_lossy());
        if !HELPER_PROGRAM.is_match(&file) && !names.contains(&file) {
            names.push(file);
        }
    }
    let encoded: String = url::form_urlencoded::byte_serialize(app_name.as_bytes()).collect();
    Some(LibraryGame {
        id: format!("epic:{app_name}"),
        name: name.into(),
        launcher: "epic",
        launch_target: format!("com.epicgames.launcher://apps/{encoded}?action=launch&silent=true"),
        process_names: names,
        icon: program.or_else(|| programs.first().cloned()),
    })
}

/// Name des Spiels, zu dem ein laufendes Programm gehört.
pub fn game_for_process<'a>(games: &'a [LibraryGame], process_name: &str) -> Option<&'a LibraryGame> {
    let wanted = process_name.to_lowercase();
    games.iter().find(|game| game.process_names.contains(&wanted))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn shortcut(name: &str, target: &str, arguments: &str) -> Shortcut {
        Shortcut {
            name: name.into(),
            path: format!(r"C:\Menu\{name}.lnk").into(),
            target: target.into(),
            arguments: arguments.into(),
            ..Default::default()
        }
    }

    #[test]
    fn recognises_games_among_shortcuts() {
        let steam = r"C:\Program Files (x86)\Steam\steam.exe";
        let game = game_from_shortcut(&shortcut("Portal", steam, "steam://rungameid/400")).unwrap();
        assert_eq!((game.id.as_str(), game.launcher), ("steam:400", "steam"));
        assert!(game.process_names.is_empty());
        assert!(game_from_shortcut(&shortcut("Steam", steam, "")).is_none());
        assert!(game_from_shortcut(&shortcut("Hilfe", steam, "")).is_none());
        assert!(game_from_shortcut(&shortcut("Editor", r"C:\Windows\notepad.exe", "")).is_none());
        let riot =
            shortcut("Valorant", r"C:\Riot Games\Riot Client\RiotClientServices.exe", "--launch-product=valorant");
        assert_eq!(game_from_shortcut(&riot).unwrap().launcher, "riot");
    }

    #[test]
    fn reads_a_steam_library_from_disk() {
        let root = std::env::temp_dir().join(format!("dashboard-steam-{}", std::process::id()));
        let install = root.join(r"steamapps\common\Portal 2");
        std::fs::create_dir_all(install.join("redist")).unwrap();
        for file in ["portal2.exe", "UnityCrashHandler.exe", r"redist\setup2.exe"] {
            std::fs::write(install.join(file), "").unwrap();
        }
        let escaped = root.to_string_lossy().replace('\\', r"\\");
        std::fs::write(root.join(r"steamapps\libraryfolders.vdf"), format!("\"0\" {{ \"path\"  \"{escaped}\" }}"))
            .unwrap();
        let manifest = "\"AppState\" { \"appid\" \"620\" \"name\" \"Portal 2\" \"installdir\" \"Portal 2\" }";
        std::fs::write(root.join(r"steamapps\appmanifest_620.acf"), manifest).unwrap();
        std::fs::write(root.join(r"steamapps\appmanifest_1.acf"), "\"appid\" \"1\" \"name\" \"Proton 9\"").unwrap();

        let libraries = steam_libraries(std::slice::from_ref(&root));
        assert_eq!(libraries.len(), 1);
        let mut collection = Collection::default();
        scan_steam_library(&libraries[0], &mut collection);
        assert_eq!(collection.games.len(), 1);
        assert_eq!(collection.games[0].process_names, ["portal2.exe"]);
        assert!(collection.games[0].icon.as_ref().unwrap().ends_with("portal2.exe"));
        assert!(game_for_process(&collection.games, "Portal2.EXE").is_some());
        std::fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn epic_manifest_skips_add_ons() {
        let mut manifest = serde_json::json!({
            "DisplayName": "Fortnite", "AppName": "Fort nite", "InstallLocation": r"C:\gibt-es-nicht",
            "LaunchExecutable": "Binaries/Fortnite.exe"
        });
        let game = game_from_epic_manifest(&manifest).unwrap();
        assert_eq!(game.process_names, ["fortnite.exe"]);
        assert!(game.launch_target.contains("apps/Fort+nite?") || game.launch_target.contains("apps/Fort%20nite?"));
        manifest["MainGameAppName"] = "Fortnite".into();
        assert!(game_from_epic_manifest(&manifest).is_none());
    }

    #[test]
    fn duplicate_names_are_listed_once() {
        let mut collection = Collection::default();
        let steam = r"C:\Steam\steam.exe";
        collection.add(game_from_shortcut(&shortcut("Portal", steam, "steam://rungameid/400")).unwrap());
        collection.add(game_from_shortcut(&shortcut("PORTAL", steam, "steam://rungameid/401")).unwrap());
        assert_eq!(collection.games.len(), 1);
    }
}
