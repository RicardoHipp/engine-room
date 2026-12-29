//! Zustand und Verhalten des Dashboards, unabhängig davon, wie es gezeichnet
//! wird.

pub mod arranging;
pub mod backend;
pub mod browser;
pub mod sidebot;
pub mod spotify;

use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use crate::model::cards::Card;
use crate::model::games::{SpotifyTrack, detect_game, spotify_track};
use crate::model::layout::Slots;
use crate::model::metrics::{Gpu, History, Snapshot};
use crate::model::settings::{
    self, LayoutProfile, MAX_LAYOUT_PROFILES, MAX_QUICK_APP_FAVORITES, Preferences, SettingsStore, TargetDisplay,
};
use crate::model::texts::Language;
use crate::model::warnings::{Warning, active_warnings};
use crate::platform::audio::AudioState;
use crate::platform::icons::Image;
use crate::platform::network_rights::{self, TrafficAccess};
use crate::platform::processes::{self, Foreground, GamePriority, MediaApps};
use crate::platform::sensors::{self, LocalTime};
use crate::platform::shell;
use crate::platform::window::{Monitor, TrayEvent, monitors};
use crate::services::apps::{LaunchItem, Launcher};
use crate::services::claude::{self, ClaudeError, Limit};
use crate::services::library::{self, LibraryGame};
use crate::services::weather::{self, Weather};
use crate::services::web;

use arranging::{Arrangement, Arranging};
use backend::{Backend, Command, Event, FileChoice, ImageSource};
use browser::Browser;
use sidebot::SideBot;
use spotify::SpotifyState;

const MAX_CLIPBOARD_ENTRIES: usize = 4;
const MAX_CLIPBOARD_CHARACTERS: usize = 100_000;
/// Im Spiel wird höchstens so oft gemessen.
const GAME_REFRESH_SECONDS: u32 = 5;
const LIBRARY_RESCAN: Duration = Duration::from_secs(30 * 60);
const LAUNCH_TIMEOUT: Duration = Duration::from_secs(120);
const SAVE_DELAY: Duration = Duration::from_millis(600);
const MAX_BACKGROUND_BYTES: usize = 2 * 1024 * 1024;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Section {
    #[default]
    Dashboard,
    SideBrows,
    SideBot,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HistoryKind {
    Cpu,
    Memory,
    Gpu,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum SettingsTab {
    #[default]
    General,
    Appearance,
    Cards,
    Quick,
    Warnings,
    Performance,
    Connections,
    Updates,
}

/// Es ist immer höchstens ein Fenster über dem Dashboard offen.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Dialog {
    Menu,
    Sections,
    Settings(SettingsTab),
    Styles,
    History(HistoryKind),
    Forecast,
    Library,
    QuickLauncher,
    SideBotSettings,
    Update,
    /// Dank an das Original, wenn dessen Fußzeile verschwindet.
    Thanks,
    /// Erklärung und Erlaubnis zur Liste der Apps in der Netzwerkkarte.
    AppTraffic,
    Welcome,
    Tutorial(usize),
}

/// Wünsche an das Programmfenster.
#[derive(Clone, Debug, PartialEq)]
pub enum WindowRequest {
    Minimize,
    ToggleFullscreen,
    Hide,
    Show,
    ApplyTargetDisplay,
    DisplaysChanged,
    WatchDesktop,
    Quit,
}

#[derive(Clone, Debug, PartialEq)]
pub struct ActiveGame {
    pub name: String,
    pub process_id: u32,
    pub process_name: String,
    pub path: PathBuf,
}

pub enum WeatherState {
    NoCity,
    Loading,
    Ready(Weather),
    Failed(String),
}

pub struct StartMenu {
    pub items: Vec<LaunchItem>,
    pub launchers: Vec<Launcher>,
    pub games: Vec<LibraryGame>,
}

/// Limits des Claude-Abos samt Stand der Abfrage.
#[derive(Default)]
pub struct ClaudeState {
    pub limits: Vec<Limit>,
    pub read_at: Option<LocalTime>,
    pub error: Option<ClaudeError>,
    pub is_waiting: bool,
    requested: Option<Instant>,
}

#[cfg(test)]
impl ClaudeState {
    /// Gilt als eben erst abgefragt.
    pub fn requested_for_test(&mut self) {
        self.is_waiting = false;
        self.requested = Some(Instant::now());
    }
}

/// Gemessene und geladene Daten.
pub struct Data {
    pub snapshot: Snapshot,
    /// Schon mindestens einmal gemessen?
    pub measured: bool,
    pub cpu_history: History,
    pub memory_history: History,
    pub gpu_history: History,
    pub audio: Option<AudioState>,
    pub spotify_volume: Option<u8>,
    pub game_volume: Option<u8>,
    pub media: MediaApps,
    pub game: Option<ActiveGame>,
    /// Gerade aus der Bibliothek gestartetes Spiel.
    pub launching: Option<(String, Instant)>,
    pub clipboard: Vec<String>,
    /// Nach dem Leeren nicht sofort wieder aufnehmen.
    clipboard_ignored: Option<String>,
    clipboard_latest: Option<String>,
    pub start_menu: Option<StartMenu>,
    start_menu_scanned: Option<Instant>,
    pub scanning: bool,
    pub weather: WeatherState,
    weather_requested: Option<Instant>,
    pub claude: ClaudeState,
    pub update: Option<Result<Option<String>, String>>,
}

/// Eingaben und Meldungen der Oberfläche, die nicht gespeichert werden.
#[derive(Default)]
pub struct View {
    pub section: Section,
    pub dialog: Option<Dialog>,
    pub arranging: Option<Arranging>,
    /// Plätze der Karten, wie sie zuletzt zu sehen waren.
    pub shown_slots: Slots,
    pub traffic_access: TrafficAccess,
    pub traffic_error: Option<String>,
    /// Die Frage von Windows nach Adminrechten ist noch offen.
    pub is_requesting_traffic: bool,
    /// Karten, die zuletzt gezeichnet wurden.
    pub shown_cards: Vec<Card>,
    pub search: String,
    pub focus_search: bool,
    pub profile_name: String,
    pub weather_input: String,
    /// Die Einstellungen sollen zum Feld für den Wetter-Ort springen.
    pub jump_to_weather_input: bool,
    pub weather_message: Option<String>,
    pub transfer_message: Option<Result<String, String>>,
    pub autostart: bool,
    pub autostart_message: Option<String>,
    pub shortcut_message: Option<String>,
    pub confirm_reset: bool,
    pub maintenance_message: Option<Result<String, String>>,
    pub background_message: Option<String>,
    pub fullscreen: bool,
    /// Angeschlossene Bildschirme, Stand beim Öffnen der Einstellungen.
    pub monitors: Vec<Monitor>,
}

pub struct Dashboard {
    pub preferences: Preferences,
    pub text: Language,
    pub data: Data,
    pub view: View,
    pub browser: Browser,
    pub sidebot: SideBot,
    pub spotify: SpotifyState,
    pub backend: Backend,
    pub window_requests: Vec<WindowRequest>,
    pub started: Instant,
    /// Fertige Bilder, die die Oberfläche noch in Texturen verwandeln muss.
    pub loaded_images: Vec<(String, Option<Image>)>,
    requested_images: HashSet<String>,
    store: SettingsStore,
    unsaved_since: Option<Instant>,
    game_priority: Option<(Option<u32>, GamePriority)>,
}

impl Dashboard {
    pub fn new(data_directory: &Path, backend: Backend) -> Self {
        let store = SettingsStore::new(data_directory);
        let preferences = store.load();
        let dialog = (!preferences.onboarding_complete).then_some(Dialog::Welcome);
        let mut dashboard = Self {
            text: Language { english: preferences.is_english() },
            data: Data {
                snapshot: Snapshot::default(),
                measured: false,
                cpu_history: History::default(),
                memory_history: History::default(),
                gpu_history: History::default(),
                audio: None,
                spotify_volume: None,
                game_volume: None,
                media: MediaApps::default(),
                game: None,
                launching: None,
                clipboard: Vec::new(),
                clipboard_ignored: None,
                clipboard_latest: None,
                start_menu: None,
                start_menu_scanned: None,
                scanning: false,
                weather: WeatherState::NoCity,
                weather_requested: None,
                claude: ClaudeState::default(),
                update: None,
            },
            view: View {
                dialog,
                weather_input: preferences.weather_city().to_string(),
                autostart: shell::autostart_enabled(),
                ..View::default()
            },
            browser: Browser::default(),
            sidebot: SideBot::new(data_directory),
            spotify: SpotifyState::new(data_directory),
            backend,
            window_requests: Vec::new(),
            started: Instant::now(),
            loaded_images: Vec::new(),
            requested_images: HashSet::new(),
            preferences,
            store,
            unsaved_since: None,
            game_priority: None,
        };
        dashboard.load_spotify_status();
        dashboard.check_for_update();
        dashboard.tick();
        dashboard
    }

    /// Merkt die Einstellungen zum Speichern vor. Beim Ziehen eines Reglers
    /// entsteht so nur ein Schreibvorgang.
    pub fn settings_changed(&mut self) {
        self.text.english = self.preferences.is_english();
        self.unsaved_since.get_or_insert_with(Instant::now);
        self.apply_game_mode();
    }

    pub fn save_now(&mut self) {
        if self.unsaved_since.take().is_some()
            && let Err(error) = self.store.save(&self.preferences)
        {
            self.view.transfer_message =
                Some(Err(self.text.f("Einstellungen konnten nicht gespeichert werden: {}", &[&error])));
        }
    }

    /// Zeitgesteuertes; wird bei jedem Ereignis und jedem Bild aufgerufen.
    pub fn tick(&mut self) {
        if self.unsaved_since.is_some_and(|since| since.elapsed() >= SAVE_DELAY) {
            self.save_now();
        }
        let shows_app_load = self.view.section == Section::Dashboard
            && self.view.shown_cards.contains(&Card::Cpu)
            // Beim Anordnen kann sie jeden Moment breit werden.
            && (self.view.arranging.is_some() || self.preferences.card_sizes.get(Card::Cpu.key()) == Some(&2))
            && self.preferences.is_element_visible("cpu-apps");
        self.backend.watch_app_load(shows_app_load);
        let shows_app_traffic = self.view.section == Section::Dashboard
            && self.view.shown_cards.contains(&Card::Network)
            && self.preferences.is_element_visible("network-apps");
        self.backend.watch_app_traffic(shows_app_traffic);
        if self.data.start_menu_scanned.is_none_or(|at| at.elapsed() >= LIBRARY_RESCAN) {
            self.rescan_start_menu();
        }
        let has_city = !self.preferences.weather_city().is_empty();
        if has_city && self.data.weather_requested.is_none_or(|at| at.elapsed() >= weather::REFRESH) {
            self.refresh_weather();
        }
        let shows_claude = self.view.section == Section::Dashboard && self.view.shown_cards.contains(&Card::Claude);
        if shows_claude && self.data.claude.requested.is_none_or(|at| at.elapsed() >= claude::REFRESH) {
            self.refresh_claude();
        }
        if self.data.launching.as_ref().is_some_and(|(_, since)| since.elapsed() >= LAUNCH_TIMEOUT) {
            self.data.launching = None;
        }
    }

    pub fn handle(&mut self, event: Event) {
        match event {
            Event::Measured(snapshot) => self.on_measured(*snapshot),
            Event::Audio(state) => self.data.audio = Some(*state),
            Event::AppVolumes { spotify, game } => {
                self.data.spotify_volume = spotify;
                self.data.game_volume = game;
            }
            Event::Media(media) => {
                if media.spotify.window_title != self.data.media.spotify.window_title {
                    self.spotify.card_message = None;
                }
                self.data.media = media;
            }
            Event::Foreground(foreground) => self.on_foreground(foreground),
            Event::ClipboardText(text) => self.on_clipboard(text),
            Event::StartMenu { items, launchers, games } => {
                self.data.scanning = false;
                self.data.start_menu = Some(StartMenu { items, launchers, games });
            }
            Event::Image { key, image } => self.loaded_images.push((key, image)),
            Event::Weather { city, result } => self.on_weather(&city, result),
            Event::ClaudeLimits(result) => self.on_claude_limits(result),
            Event::SpotifyStatus(result) => self.on_spotify_status(result),
            Event::SpotifyPlaylists(result) => self.on_spotify_playlists(result),
            Event::SpotifyAdded(result) => self.on_spotify_added(result),
            Event::SideBotProgress { chat, text } => {
                if let Some((waiting_chat, progress)) = &mut self.sidebot.waiting
                    && *waiting_chat == chat
                {
                    *progress = self.text.t(&text).into();
                }
            }
            Event::SideBotAnswer { chat, result } => self.on_sidebot_answer(chat, result),
            Event::SideBotTranslation(result) => self.on_translation(result),
            Event::SideBotTest(result) => {
                self.sidebot.draft.busy = false;
                self.sidebot.draft.message =
                    Some(result.map(|text| self.text.t(&text).into()).map_err(|error| self.text.error(&error)));
            }
            Event::SideBotModels(result) => self.on_ollama_models(result),
            Event::Update(result) => self.on_update(result),
            Event::FileChosen(choice) => self.on_file(choice),
            Event::TrafficAccess(result) => {
                self.view.is_requesting_traffic = false;
                match result {
                    Ok(access) => self.view.traffic_access = access,
                    Err(error) => self.view.traffic_error = Some(error),
                }
            }
            Event::Tray(event) => self.on_tray(event),
            Event::Browser { tab, event } => self.browser.handle(tab, event),
        }
        self.tick();
    }

    fn on_measured(&mut self, snapshot: Snapshot) {
        self.data.snapshot = snapshot;
        self.data.measured = true;
        let cpu = self.data.snapshot.cpu.load;
        let memory = self.data.snapshot.memory.used_percent();
        let gpu = self.selected_gpus().first().and_then(|gpu| gpu.load);
        self.data.cpu_history.push(cpu);
        self.data.memory_history.push(memory);
        if let Some(load) = gpu {
            self.data.gpu_history.push(load);
        }
    }

    // --- Grafikkarten und Warnungen ---

    /// Kennungen und Namen der auswählbaren Karten.
    pub fn physical_gpus(&self) -> Vec<&Gpu> {
        self.data.snapshot.gpus.iter().filter(|gpu| !gpu.is_virtual()).collect()
    }

    /// Angezeigte Karten: eine oder bei "both" die ersten zwei.
    pub fn selected_gpus(&self) -> Vec<&Gpu> {
        let gpus = self.physical_gpus();
        let mode = self.preferences.gpu_display_mode.as_deref().unwrap_or_default();
        if mode == "both" && gpus.len() > 1 {
            return gpus.into_iter().take(2).collect();
        }
        let chosen = mode.strip_prefix("gpu-").and_then(|number| number.parse::<usize>().ok());
        let preferred = || gpus.iter().position(|gpu| matches!(gpu.vendor.as_str(), "NVIDIA" | "AMD")).unwrap_or(0);
        let index = chosen.filter(|&index| index < gpus.len()).unwrap_or_else(preferred);
        gpus.get(index).copied().into_iter().collect()
    }

    pub fn warnings(&self) -> Vec<Warning> {
        if !self.data.measured {
            return Vec::new();
        }
        active_warnings(&self.data.snapshot, &self.selected_gpus(), &self.preferences.system_warnings)
    }

    // --- Spiel und Spielmodus ---

    fn on_foreground(&mut self, foreground: Option<Foreground>) {
        let own_window = foreground.as_ref().is_some_and(|window| window.process_id == std::process::id());
        if own_window {
            // Ein Klick ins Dashboard beendet das Spiel nicht.
            if self.data.game.as_ref().is_some_and(|game| !processes::is_running(game.process_id)) {
                self.set_game(None);
            }
            return;
        }
        let game = foreground.and_then(|window| {
            let games = self.data.start_menu.as_ref().map_or(&[][..], |menu| &menu.games);
            let known = library::game_for_process(games, &window.process_name).map(|game| game.name.as_str());
            let name = detect_game(&window.process_name, &window.path, &window.window_title, known)?;
            Some(ActiveGame {
                name,
                process_id: window.process_id,
                process_name: window.process_name,
                path: window.path.into(),
            })
        });
        self.set_game(game);
    }

    fn set_game(&mut self, game: Option<ActiveGame>) {
        if self.data.game == game {
            return;
        }
        if game.is_some() {
            self.data.launching = None;
        }
        self.backend.command(Command::WatchGame(game.as_ref().map(|game| game.process_name.clone())));
        self.data.game_volume = None;
        self.data.game = game;
        self.apply_game_mode();
    }

    pub fn is_game_mode(&self) -> bool {
        self.preferences
            .game_mode_override
            .unwrap_or_else(|| self.data.game.is_some() && self.preferences.game_mode_enabled != Some(false))
    }

    /// Im Spielmodus gehört die Rechenzeit dem Spiel.
    pub fn glides_bars(&self) -> bool {
        self.preferences.has_smooth_bars() && !self.is_game_mode()
    }

    pub fn set_smooth_bars(&mut self, smooth: bool) {
        self.preferences.smooth_bars = Some(smooth);
        self.settings_changed();
    }

    pub fn toggle_game_mode(&mut self) {
        self.preferences.game_mode_override = Some(!self.is_game_mode());
        self.settings_changed();
    }

    /// Passt Messabstand und Prozessprioritäten an.
    fn apply_game_mode(&mut self) {
        let active = self.is_game_mode();
        let seconds = self.preferences.refresh_seconds();
        self.backend.set_refresh_seconds(if active { seconds.max(GAME_REFRESH_SECONDS) } else { seconds });
        let process_id = self.data.game.as_ref().map(|game| game.process_id);
        let applied = self.game_priority.as_ref().map(|(id, _)| *id);
        let wanted = active.then_some(process_id);
        if applied != wanted {
            // Erst zurückstellen, dann neu setzen.
            self.game_priority = None;
            self.game_priority = wanted.map(|id| (id, GamePriority::apply(id)));
        }
    }

    pub fn launch_game(&mut self, game: &LibraryGame) {
        match shell::open(&game.launch_target) {
            Ok(()) => self.data.launching = Some((game.name.clone(), Instant::now())),
            Err(_) => self.data.launching = None,
        }
    }

    // --- Anordnung ---

    /// Gültige Anordnung, im Spielmodus die des gewählten Profils.
    pub fn arrangement(&self) -> Arrangement {
        let base = Arrangement::of(&self.preferences);
        if !self.is_game_mode() {
            return base;
        }
        let wanted = self.preferences.game_layout_profile.as_deref();
        let profile = self.preferences.layout_profiles.iter().find(|profile| Some(profile.id.as_str()) == wanted);
        let mut arrangement = profile.map_or(base.clone(), |profile| base.with_profile(profile));
        arrangement.hidden.retain(|key| key != Card::Batteries.key());
        arrangement
    }

    /// Im Spielmodus sind die Geräteakkus immer zu sehen.
    pub fn can_hide(&self, card: Card) -> bool {
        card != Card::Batteries || !self.is_game_mode()
    }

    pub fn open_app_traffic(&mut self) {
        self.view.traffic_access = network_rights::access();
        self.view.traffic_error = None;
        self.open(Dialog::AppTraffic);
    }

    pub fn request_app_traffic(&mut self) {
        self.view.traffic_error = None;
        self.view.is_requesting_traffic = true;
        self.backend.run(|emitter| emitter.emit(Event::TrafficAccess(network_rights::request())));
    }

    pub fn set_footer_visible(&mut self, visible: bool) {
        self.preferences.footer_hidden = !visible;
        self.settings_changed();
        if !visible {
            self.open(Dialog::Thanks);
        }
    }

    /// Profil, dessen Anordnung im Spielmodus gerade zu sehen ist.
    fn shown_profile(&mut self) -> Option<&mut LayoutProfile> {
        if !self.is_game_mode() {
            return None;
        }
        let wanted = self.preferences.game_layout_profile.as_deref()?;
        self.preferences.layout_profiles.iter_mut().find(|profile| profile.id == wanted)
    }

    /// Blendet eine Karte dort aus, wo die gezeigte Anordnung herkommt: im
    /// Spielmodus im gewählten Profil, sonst in den Einstellungen.
    pub fn hide_card(&mut self, card: Card) {
        let hidden_cards = self.shown_hidden_cards();
        if !hidden_cards.iter().any(|key| key == card.key()) {
            hidden_cards.push(card.key().into());
            self.settings_changed();
        }
    }

    fn shown_hidden_cards(&mut self) -> &mut Vec<String> {
        // Zweimal suchen, weil der Zugriff aufs Profil sonst die Einstellungen sperrt.
        if self.shown_profile().is_some_and(|profile| profile.hidden_cards.is_some())
            && let Some(id) = self.preferences.game_layout_profile.clone()
        {
            let mut profiles = self.preferences.layout_profiles.iter_mut();
            if let Some(cards) = profiles.find(|profile| profile.id == id).and_then(|p| p.hidden_cards.as_mut()) {
                return cards;
            }
        }
        &mut self.preferences.hidden_cards
    }

    /// Ausgeblendete Karten, die sich hinzufügen lassen.
    pub fn addable_cards(&self) -> Vec<Card> {
        let arrangement = self.arrangement();
        Card::ALL.into_iter().filter(|&card| arrangement.is_hidden(card)).collect()
    }

    /// Blendet eine Karte wieder ein, möglichst auf dem Platz `wanted`.
    pub fn add_card(&mut self, card: Card, wanted: Option<usize>) {
        let is_automatic = self.arrangement().slots.is_empty() && wanted.is_none();
        if is_automatic || self.view.shown_slots.is_empty() {
            self.shown_hidden_cards().retain(|key| key != card.key());
            self.settings_changed();
            return;
        }
        self.start_arranging();
        // Passt sie nicht, bleibt der Anordnen-Modus mit der Meldung offen.
        if self.view.arranging.as_mut().is_some_and(|arranging| arranging.add(card, wanted)) {
            self.finish_arranging();
        }
    }

    pub fn start_arranging(&mut self) {
        self.view.dialog = None;
        self.view.section = Section::Dashboard;
        self.view.arranging =
            Some(Arranging::start(self.arrangement(), &self.view.shown_slots, self.preferences.clock_position()));
    }

    /// Eine Karte wurde angefasst und wird ohne Umweg verschoben.
    pub fn start_moving(&mut self, card: Card, grab_offset: usize) {
        self.start_arranging();
        if let Some(arranging) = &mut self.view.arranging {
            arranging.is_direct = true;
            arranging.grab(card, grab_offset);
        }
    }

    pub fn finish_arranging(&mut self) {
        if let Some(arranging) = self.view.arranging.take() {
            let (arrangement, clock_position) = arranging.finish();
            self.preferences.clock_position_percent = Some(clock_position);
            self.store_arrangement(arrangement);
        }
    }

    fn store_arrangement(&mut self, arrangement: Arrangement) {
        match self.shown_profile() {
            Some(profile) => *profile = arrangement.to_profile(profile.id.clone(), profile.name.clone()),
            None => arrangement.store(&mut self.preferences),
        }
        self.settings_changed();
    }

    /// Macht eine Karte breit oder wieder schmal.
    pub fn toggle_card_size(&mut self, card: Card) {
        let mut arrangement = self.arrangement();
        if arrangement.slots.is_empty() {
            // Das automatische Raster findet selbst Platz.
            arrangement.toggle_size(card);
            self.store_arrangement(arrangement);
            return;
        }
        self.start_arranging();
        // Passt sie nicht, bleibt der Anordnen-Modus mit der Meldung offen.
        if self.view.arranging.as_mut().is_some_and(|arranging| arranging.toggle_size(card)) {
            self.finish_arranging();
        }
    }

    pub fn save_layout_profile(&mut self) {
        let profiles = &mut self.preferences.layout_profiles;
        let mut name: String = self.view.profile_name.trim().chars().take(32).collect();
        if name.is_empty() {
            name = format!("Layout {}", profiles.len() + 1);
        }
        let number = (1..).find(|n| !profiles.iter().any(|p| p.id == format!("layout-{n}"))).unwrap_or(0);
        let arrangement = Arrangement::of(&self.preferences);
        let profiles = &mut self.preferences.layout_profiles;
        profiles.push(arrangement.to_profile(format!("layout-{number}"), name));
        let surplus = profiles.len().saturating_sub(MAX_LAYOUT_PROFILES);
        profiles.drain(..surplus);
        self.view.profile_name.clear();
        self.settings_changed();
    }

    pub fn apply_layout_profile(&mut self, id: &str) {
        if let Some(profile) = self.preferences.layout_profiles.iter().find(|profile| profile.id == id) {
            Arrangement::of(&self.preferences).with_profile(profile).store(&mut self.preferences);
            self.settings_changed();
        }
    }

    // --- Startmenü ---

    pub fn rescan_start_menu(&mut self) {
        self.data.start_menu_scanned = Some(Instant::now());
        self.data.scanning = true;
        self.backend.scan_start_menu();
    }

    pub fn launch_items(&self) -> &[LaunchItem] {
        self.data.start_menu.as_ref().map_or(&[], |menu| &menu.items)
    }

    pub fn toggle_quick_app(&mut self, id: &str) {
        let favorites = &mut self.preferences.quick_app_favorites;
        if let Some(index) = favorites.iter().position(|favorite| favorite == id) {
            favorites.remove(index);
        } else if favorites.len() < MAX_QUICK_APP_FAVORITES {
            favorites.push(id.to_string());
        }
        self.settings_changed();
    }

    // --- Spotify- und Discord-Fenster ---

    pub fn current_track(&self) -> Option<SpotifyTrack> {
        let title = &self.data.media.spotify.window_title;
        (self.data.media.spotify.running && title.contains(" - ")).then(|| spotify_track(title))
    }

    // --- Zwischenablage ---

    fn on_clipboard(&mut self, text: String) {
        let usable = !text.trim().is_empty() && text.chars().count() <= MAX_CLIPBOARD_CHARACTERS;
        self.data.clipboard_latest = Some(text.clone());
        if !usable || self.data.clipboard_ignored.as_ref() == Some(&text) {
            return;
        }
        self.data.clipboard_ignored = None;
        self.data.clipboard.retain(|entry| *entry != text);
        self.data.clipboard.insert(0, text);
        self.data.clipboard.truncate(MAX_CLIPBOARD_ENTRIES);
    }

    pub fn clear_clipboard(&mut self) {
        self.data.clipboard.clear();
        self.data.clipboard_ignored = self.data.clipboard_latest.clone();
    }

    // --- Wetter ---

    fn refresh_weather(&mut self) {
        self.data.weather_requested = Some(Instant::now());
        if !matches!(self.data.weather, WeatherState::Ready(_)) {
            self.data.weather = WeatherState::Loading;
        }
        let city = self.preferences.weather_city().to_string();
        self.backend.run(move |emitter| {
            let result = weather::fetch(&city, weather::OPEN_METEO);
            emitter.emit(Event::Weather { city, result });
        });
    }

    fn on_weather(&mut self, city: &str, result: Result<Weather, String>) {
        if city != self.preferences.weather_city() {
            return; // Antwort auf einen inzwischen geänderten Ort
        }
        self.view.weather_message = Some(match &result {
            Ok(_) => self.text.t("Ort gespeichert. Wetterdaten werden etwa alle 15 Minuten aktualisiert.").into(),
            Err(message) => self.text.error(message),
        });
        self.data.weather = match result {
            Ok(weather) => WeatherState::Ready(weather),
            // Veraltete Werte sind besser als keine, solange der Ort stimmt.
            Err(_) if matches!(self.data.weather, WeatherState::Ready(_)) => return,
            Err(message) => WeatherState::Failed(self.text.error(&message)),
        };
    }

    pub fn save_weather_city(&mut self) {
        let city: String = self.view.weather_input.trim().chars().take(80).collect();
        self.data.weather_requested = None;
        self.data.weather = WeatherState::NoCity;
        self.view.weather_message = Some(if city.is_empty() {
            self.text.t("Kein Ort festgelegt. Wetter wird nicht abgerufen.").into()
        } else {
            self.text.t("Ort gespeichert. Wetter wird aktualisiert...").into()
        });
        self.preferences.weather_location = Some(city);
        self.settings_changed();
        self.tick();
    }

    // --- Claude ---

    pub fn refresh_claude(&mut self) {
        let state = &mut self.data.claude;
        // Eine Version, die statt der Limits eine echte Antwort holt, wird nicht noch einmal gefragt.
        if state.is_waiting || state.error == Some(ClaudeError::Unsupported) {
            return;
        }
        state.is_waiting = true;
        state.requested = Some(Instant::now());
        self.backend.run(|emitter| emitter.emit(Event::ClaudeLimits(claude::fetch())));
    }

    fn on_claude_limits(&mut self, result: Result<Vec<Limit>, ClaudeError>) {
        let state = &mut self.data.claude;
        state.is_waiting = false;
        state.error = result.as_ref().err().copied();
        // Nach einem Fehler bleiben die letzten Werte mit ihrem Stand stehen.
        if let Ok(limits) = result {
            state.limits = limits;
            state.read_at = Some(sensors::local_time());
        }
    }

    /// Beim ersten Start mit dieser Karte: Ohne Claude Code bleibt sie versteckt.
    pub fn offer_claude_card(&mut self, is_installed: bool) {
        if self.preferences.claude_card_offered {
            return;
        }
        self.preferences.claude_card_offered = true;
        if !is_installed {
            let key = Card::Claude.key();
            let profiles = self.preferences.layout_profiles.iter_mut().filter_map(|p| p.hidden_cards.as_mut());
            for hidden in profiles.chain([&mut self.preferences.hidden_cards]) {
                if !hidden.iter().any(|name| name == key) {
                    hidden.push(key.to_string());
                }
            }
        }
        self.settings_changed();
    }

    // --- Bilder ---

    /// Fordert ein Bild einmalig an.
    pub fn request_image(&mut self, key: &str, source: impl FnOnce() -> ImageSource) {
        if self.requested_images.insert(key.to_string()) {
            self.backend.request_image(key.to_string(), source());
        }
    }

    // --- Einstellungen, Dateien, Wartung ---

    pub fn choose_import(&self) {
        self.choose_file(|| {
            let path = crate::platform::dialogs::open_file(("JSON (*.json)", "*.json"))?;
            let too_large = std::fs::metadata(&path).ok()?.len() > settings::MAX_IMPORT_BYTES;
            Some(FileChoice::Import(if too_large { String::new() } else { std::fs::read_to_string(path).ok()? }))
        });
    }

    pub fn choose_export(&self) {
        self.choose_file(|| {
            crate::platform::dialogs::save_file(("JSON (*.json)", "*.json"), "engine-room-einstellungen.json", "json")
                .map(FileChoice::Export)
        });
    }

    pub fn choose_background_image(&self) {
        self.choose_file(|| {
            crate::platform::dialogs::open_file(("Bilder", "*.png;*.jpg;*.jpeg;*.webp;*.bmp;*.gif"))
                .map(FileChoice::BackgroundImage)
        });
    }

    fn choose_file(&self, dialog: impl FnOnce() -> Option<FileChoice> + Send + 'static) {
        self.backend.run(move |emitter| {
            if let Some(choice) = dialog() {
                emitter.emit(Event::FileChosen(choice));
            }
        });
    }

    fn on_file(&mut self, choice: FileChoice) {
        match choice {
            FileChoice::Import(content) => {
                self.view.transfer_message = Some(match settings::import_json(&self.preferences, &content) {
                    Ok(preferences) => {
                        self.replace_preferences(preferences);
                        Ok(self.text.t("Einstellungen wurden importiert.").into())
                    }
                    Err(error) => Err(self.text.f("Import fehlgeschlagen: {}", &[&self.text.error(&error)])),
                });
            }
            FileChoice::Export(path) => {
                self.view.transfer_message =
                    Some(match std::fs::write(path, settings::export_json(&self.preferences)) {
                        Ok(()) => Ok(self.text.t("Einstellungen wurden exportiert.").into()),
                        Err(error) => Err(self.text.f("Export fehlgeschlagen: {}", &[&error])),
                    });
            }
            FileChoice::BackgroundImage(path) => self.set_background_image(&path),
        }
    }

    fn set_background_image(&mut self, path: &Path) {
        use base64::Engine;
        let bytes = std::fs::read(path).unwrap_or_default();
        let kind = image::guess_format(&bytes).ok().map(|format| format.to_mime_type());
        self.view.background_message = match kind {
            _ if bytes.len() > MAX_BACKGROUND_BYTES => {
                Some(self.text.t("Bitte ein Bild mit höchstens 2 MB wählen.").into())
            }
            None => Some(self.text.t("Diese Datei ist kein lesbares Bild.").into()),
            Some(kind) => {
                let data = base64::engine::general_purpose::STANDARD.encode(&bytes);
                self.preferences.custom_background_image = Some(format!("data:{kind};base64,{data}"));
                self.settings_changed();
                None
            }
        };
    }

    fn replace_preferences(&mut self, preferences: Preferences) {
        self.preferences = preferences;
        self.view.weather_input = self.preferences.weather_city().to_string();
        self.data.weather = WeatherState::NoCity;
        self.data.weather_requested = None;
        self.window_requests.push(WindowRequest::ApplyTargetDisplay);
        self.settings_changed();
    }

    /// Alles auf Standard; Willkommen und Tutorial erscheinen nicht erneut.
    pub fn reset_settings(&mut self) {
        self.replace_preferences(Preferences {
            onboarding_complete: true,
            tutorial_complete: true,
            language: self.preferences.language.clone(),
            ..Preferences::first_start()
        });
        self.set_autostart(false);
        self.set_desktop_shortcut(false);
        self.view.confirm_reset = false;
        self.view.maintenance_message =
            Some(Ok(self.text.t("Engine Room wurde auf die Standardeinstellungen zurückgesetzt.").into()));
    }

    pub fn set_autostart(&mut self, enabled: bool) {
        let result = shell::set_autostart(enabled);
        // Anzeigen, was wirklich eingetragen ist.
        self.view.autostart = shell::autostart_enabled();
        self.preferences.auto_start = Some(self.view.autostart);
        self.view.autostart_message = result.err();
        self.settings_changed();
    }

    pub fn set_desktop_shortcut(&mut self, enabled: bool) {
        let result =
            shell::desktop_directory().ok_or_else(|| "Desktop-Ordner nicht gefunden".to_string()).and_then(|desktop| {
                let program = std::env::current_exe().map_err(|error| error.to_string())?;
                shell::set_shortcut(&desktop, &program, enabled)
            });
        if result.is_ok() {
            self.preferences.desktop_shortcut = Some(enabled);
        }
        self.view.shortcut_message = result.err();
        self.settings_changed();
    }

    pub fn open_temp_folder(&mut self) {
        self.view.maintenance_message = Some(match shell::open_temp_folder() {
            Ok(()) => Ok(self.text.t("Windows-Temp-Ordner ist geöffnet. Prüfe Dateien, bevor du sie löschst.").into()),
            Err(error) => Err(error),
        });
    }

    pub fn check_for_update(&mut self) {
        self.data.update = None;
        self.backend.run(|emitter| emitter.emit(Event::Update(web::newer_version())));
    }

    fn on_update(&mut self, result: Result<Option<String>, String>) {
        let has_update = matches!(result, Ok(Some(_)));
        // Nur einmal je Programmstart und nie über einem offenen Fenster.
        if has_update && self.data.update.is_none() && self.view.dialog.is_none() && self.view.arranging.is_none() {
            self.view.dialog = Some(Dialog::Update);
        }
        self.data.update = Some(result);
    }

    fn on_tray(&mut self, event: TrayEvent) {
        self.window_requests.push(match event {
            TrayEvent::Show => WindowRequest::Show,
            TrayEvent::Quit => WindowRequest::Quit,
            TrayEvent::DesktopMayCover => WindowRequest::WatchDesktop,
            TrayEvent::DisplaysChanged => {
                self.view.monitors = monitors();
                WindowRequest::DisplaysChanged
            }
            TrayEvent::ChooseDisplay(display) => {
                self.set_target_display(display);
                return;
            }
        });
    }

    pub fn set_target_display(&mut self, display: Option<TargetDisplay>) {
        self.preferences.target_display = display;
        self.settings_changed();
        self.window_requests.push(WindowRequest::ApplyTargetDisplay);
    }

    // --- Fenster über dem Dashboard ---

    pub fn open_weather_settings(&mut self) {
        self.open(Dialog::Settings(SettingsTab::Quick));
        self.view.jump_to_weather_input = true;
    }

    pub fn open(&mut self, dialog: Dialog) {
        self.view.search.clear();
        self.view.focus_search = true;
        match dialog {
            Dialog::SideBotSettings => self.sidebot.open_settings(),
            Dialog::Settings(_) => {
                self.view.confirm_reset = false;
                self.view.monitors = monitors();
            }
            _ => {}
        }
        self.view.dialog = Some(dialog);
    }

    pub fn show_section(&mut self, section: Section) {
        self.view.section = section;
        self.view.dialog = None;
        self.view.arranging = None;
        if section == Section::SideBrows && self.browser.tabs.is_empty() {
            self.browser.open_tab(browser::START_PAGE);
        }
    }

    /// Escape schließt das Oberste. Willkommen bleibt, bis es erledigt ist.
    pub fn escape(&mut self) {
        match self.view.dialog {
            Some(Dialog::Welcome) => {}
            Some(Dialog::Tutorial(_)) => self.finish_tutorial(),
            Some(_) => self.view.dialog = None,
            None if self.sidebot.translator.open => self.sidebot.translator.open = false,
            None => self.view.arranging = None,
        }
    }

    pub fn finish_welcome(&mut self, shortcut: bool, autostart: bool) {
        self.preferences.onboarding_complete = true;
        if shortcut {
            self.set_desktop_shortcut(true);
        }
        if autostart {
            self.set_autostart(true);
        }
        self.settings_changed();
        self.start_tutorial();
    }

    pub fn start_tutorial(&mut self) {
        self.show_section(Section::Dashboard);
        self.view.dialog = Some(Dialog::Tutorial(0));
    }

    pub fn finish_tutorial(&mut self) {
        self.view.dialog = None;
        self.preferences.tutorial_complete = true;
        self.settings_changed();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    pub fn dashboard(name: &str) -> (Dashboard, PathBuf) {
        let folder = std::env::temp_dir().join(format!("dashboard-app-{name}-{}", std::process::id()));
        std::fs::create_dir_all(&folder).unwrap();
        (Dashboard::new(&folder, Backend::offline()), folder)
    }

    #[test]
    fn claude_card_hides_without_claude_code() {
        let (mut app, folder) = dashboard("claude");
        app.preferences.layout_profiles =
            vec![settings::LayoutProfile { hidden_cards: Some(Vec::new()), ..Default::default() }];
        app.offer_claude_card(false);
        assert!(app.preferences.is_card_hidden("claude-card"));
        assert_eq!(app.preferences.layout_profiles[0].hidden_cards.as_ref().unwrap(), &["claude-card"]);
        // Von Hand eingeblendet bleibt sie sichtbar.
        app.preferences.hidden_cards.clear();
        app.offer_claude_card(false);
        assert!(!app.preferences.is_card_hidden("claude-card"));
        std::fs::remove_dir_all(folder).unwrap();
    }

    #[test]
    fn claude_limits_survive_an_error() {
        let (mut app, folder) = dashboard("claude-fehler");
        app.view.shown_cards = vec![Card::Claude];
        app.tick();
        assert!(app.data.claude.is_waiting);
        let limit = Limit { period: claude::Period::Week, used_percent: 28.0, reset: None };
        app.handle(Event::ClaudeLimits(Ok(vec![limit])));
        assert!(!app.data.claude.is_waiting && app.data.claude.read_at.is_some());
        app.refresh_claude();
        app.handle(Event::ClaudeLimits(Err(ClaudeError::Unsupported)));
        assert_eq!(app.data.claude.limits.len(), 1);
        // Kein zweiter Versuch, der wieder etwas kosten würde.
        app.refresh_claude();
        assert!(!app.data.claude.is_waiting);
        std::fs::remove_dir_all(folder).unwrap();
    }

    fn foreground(name: &str, path: &str) -> Event {
        Event::Foreground(Some(Foreground {
            process_id: 4,
            process_name: name.into(),
            path: path.into(),
            window_title: "Titel".into(),
        }))
    }

    #[test]
    fn game_switches_game_mode_and_layout() {
        let (mut app, folder) = dashboard("spiel");
        app.preferences.hidden_cards = vec!["battery-devices-card".into()];
        app.preferences.layout_profiles.push(
            Arrangement { hidden: vec!["disk-card".into()], ..Default::default() }
                .to_profile("layout-1".into(), "Spiel".into()),
        );
        app.preferences.game_layout_profile = Some("layout-1".into());
        assert!(!app.is_game_mode());
        app.handle(foreground("cs2.exe", r"D:\Steam\steamapps\common\cs2\cs2.exe"));
        assert!(app.is_game_mode());
        assert!(app.arrangement().is_hidden(Card::Disk));
        assert!(!app.arrangement().is_hidden(Card::Batteries));
        assert!(!app.can_hide(Card::Batteries));
        app.hide_card(Card::Cpu);
        assert!(app.arrangement().is_hidden(Card::Cpu), "gilt für das Profil im Spielmodus");
        assert!(!app.preferences.is_card_hidden(Card::Cpu.key()));
        app.handle(foreground("explorer.exe", r"C:\Windows\explorer.exe"));
        assert!(!app.is_game_mode());
        assert!(!app.arrangement().is_hidden(Card::Disk));
        app.toggle_game_mode();
        assert!(app.is_game_mode());
        app.toggle_game_mode();
        assert!(!app.is_game_mode());
        std::fs::remove_dir_all(folder).unwrap();
    }

    #[test]
    fn clipboard_keeps_four_and_forgets_after_clearing() {
        let (mut app, folder) = dashboard("ablage");
        for text in ["a", "b", "c", "d", "e", "b", "  "] {
            app.handle(Event::ClipboardText(text.into()));
        }
        assert_eq!(app.data.clipboard, ["b", "e", "d", "c"]);
        app.handle(Event::ClipboardText("b".into()));
        app.clear_clipboard();
        app.handle(Event::ClipboardText("b".into()));
        assert!(app.data.clipboard.is_empty());
        app.handle(Event::ClipboardText("neu".into()));
        assert_eq!(app.data.clipboard, ["neu"]);
        std::fs::remove_dir_all(folder).unwrap();
    }

    #[test]
    fn settings_survive_a_restart_and_import() {
        let (mut app, folder) = dashboard("neustart");
        app.preferences.onboarding_complete = true;
        app.view.profile_name = "Abend".into();
        app.save_layout_profile();
        app.save_now();
        let again = Dashboard::new(&folder, Backend::offline());
        assert_eq!(again.preferences.layout_profiles[0].name, "Abend");
        assert_eq!(again.view.dialog, None);

        app.handle(Event::FileChosen(FileChoice::Import(r#"{"preferences":{"language":"en"}}"#.into())));
        assert!(app.text.english);
        assert!(app.view.transfer_message.as_ref().unwrap().is_ok());
        app.handle(Event::FileChosen(FileChoice::Import("kaputt".into())));
        assert!(app.view.transfer_message.as_ref().unwrap().is_err());
        let export = folder.join("export.json");
        app.handle(Event::FileChosen(FileChoice::Export(export.clone())));
        assert!(std::fs::read_to_string(export).unwrap().contains("Abend"));
        std::fs::remove_dir_all(folder).unwrap();
    }

    #[test]
    fn gpu_selection_prefers_real_cards() {
        let (mut app, folder) = dashboard("gpu");
        let card = |vendor: &str, model: &str| Gpu { vendor: vendor.into(), model: model.into(), ..Gpu::default() };
        app.data.snapshot.gpus =
            vec![card("", "spacedesk Graphics Adapter"), card("Intel", "UHD"), card("NVIDIA", "RTX")];
        assert_eq!(app.selected_gpus()[0].model, "RTX");
        app.preferences.gpu_display_mode = Some("gpu-0".into());
        assert_eq!(app.selected_gpus()[0].model, "UHD");
        app.preferences.gpu_display_mode = Some("both".into());
        assert_eq!(app.selected_gpus().len(), 2);
        std::fs::remove_dir_all(folder).unwrap();
    }

    #[test]
    fn answer_for_an_old_city_is_ignored() {
        let (mut app, folder) = dashboard("wetter");
        app.view.weather_input = "Hamburg".into();
        app.save_weather_city();
        app.handle(Event::Weather { city: "Berlin".into(), result: Ok(Weather::default()) });
        assert!(matches!(app.data.weather, WeatherState::Loading));
        app.handle(Event::Weather { city: "Hamburg".into(), result: Err("weg".into()) });
        assert!(matches!(app.data.weather, WeatherState::Failed(_)));
        std::fs::remove_dir_all(folder).unwrap();
    }
}
