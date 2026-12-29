//! Hintergrundarbeit. Die Oberfläche schickt Aufträge und bekommt Ergebnisse
//! als [`Event`] zurück; sie wartet nie auf Windows oder das Netz.

use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::sync::mpsc::{Receiver, RecvTimeoutError, Sender, channel};
use std::time::{Duration, Instant};

use crate::model::metrics::Snapshot;
use crate::platform::audio::{self, AudioState, Direction};
use crate::platform::cpu_usage::AppLoadSampler;
use crate::platform::icons::Image;
use crate::platform::network_rights::TrafficAccess;
use crate::platform::network_usage::AppTrafficSampler;
use crate::platform::processes::{self, Foreground, MediaApps};
use crate::platform::shell::MediaKey;
use crate::platform::window::TrayEvent;
use crate::platform::{clipboard, icons, initialize_com, shell, shortcuts};
use crate::services::apps::{self, LaunchItem, Launcher};
use crate::services::claude::{ClaudeError, Limit};
use crate::services::library::{self, LibraryGame};
use crate::services::sidebot::Message;
use crate::services::spotify::{Playlist, Status as SpotifyStatus};
use crate::services::weather::Weather;
use crate::services::web;

/// Ergebnis eines Einstellungs-Dateidialogs.
#[derive(Debug)]
pub enum FileChoice {
    Import(String),
    Export(PathBuf),
    BackgroundImage(PathBuf),
}

#[derive(Debug)]
pub enum Event {
    Measured(Box<Snapshot>),
    Audio(Box<AudioState>),
    /// Lautstärke von Spotify und vom laufenden Spiel.
    AppVolumes {
        spotify: Option<u8>,
        game: Option<u8>,
    },
    Media(MediaApps),
    Foreground(Option<Foreground>),
    ClipboardText(String),
    StartMenu {
        items: Vec<LaunchItem>,
        launchers: Vec<Launcher>,
        games: Vec<LibraryGame>,
    },
    Image {
        key: String,
        image: Option<Image>,
    },
    Weather {
        city: String,
        result: Result<Weather, String>,
    },
    ClaudeLimits(Result<Vec<Limit>, ClaudeError>),
    SpotifyStatus(Result<SpotifyStatus, String>),
    SpotifyPlaylists(Result<Vec<Playlist>, String>),
    SpotifyAdded(Result<String, String>),
    SideBotProgress {
        chat: u64,
        text: String,
    },
    SideBotAnswer {
        chat: u64,
        result: Result<Message, String>,
    },
    SideBotTranslation(Result<String, String>),
    SideBotTest(Result<String, String>),
    SideBotModels(Result<Vec<String>, String>),
    Update(Result<Option<String>, String>),
    FileChosen(FileChoice),
    /// Antwort auf die Bitte, den Verkehr je App mitlesen zu dürfen.
    TrafficAccess(Result<TrafficAccess, String>),
    Tray(TrayEvent),
    Browser {
        tab: u64,
        event: BrowserEvent,
    },
}

/// Rückmeldung einer eingebetteten Webseite.
#[derive(Debug)]
pub enum BrowserEvent {
    Title(String),
    Address(String),
    Loading(bool),
    OpenTab(String),
    /// Strg+L in der Webseite.
    FocusAddress,
}

/// Aufträge an den Thread, der Windows beobachtet und steuert.
#[derive(Clone, Debug, PartialEq)]
pub enum Command {
    SetVolume(Direction, u8),
    SetMuted(Direction, bool),
    SetDefaultDevice(String),
    SetAppVolume(String, u8),
    /// Programm, dessen Lautstärke mitgelesen wird.
    WatchGame(Option<String>),
    Media(MediaCommand),
    Discord(u8),
    CopyText(String),
    Refresh,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum MediaCommand {
    Previous,
    PlayPause,
    Next,
}

#[derive(Clone, Debug)]
pub enum ImageSource {
    /// Das erste Symbol, das sich lesen lässt.
    Program(Vec<PathBuf>),
    Favicon(String),
    Artwork {
        title: String,
        artist: String,
    },
}

/// Schickt Ergebnisse und weckt die Oberfläche.
#[derive(Clone)]
pub struct Emitter {
    sender: Sender<Event>,
    wake: Arc<dyn Fn() + Send + Sync>,
}

impl Emitter {
    pub fn new(sender: Sender<Event>, wake: Arc<dyn Fn() + Send + Sync>) -> Self {
        Self { sender, wake }
    }

    pub fn emit(&self, event: Event) {
        if self.sender.send(event).is_ok() {
            (self.wake)();
        }
    }
}

struct Running {
    emitter: Emitter,
    refresh_seconds: Arc<AtomicU32>,
    /// Nur bei sichtbarer Anzeige lohnt der Aufwand, jede Übertragung zu zählen.
    watch_app_load: Arc<AtomicBool>,
    watch_app_traffic: Arc<AtomicBool>,
    measure_now: Sender<()>,
    commands: Sender<Command>,
    images: Sender<(String, ImageSource)>,
}

/// Zugang zur Hintergrundarbeit; ohne Threads für die Tests der Oberfläche.
pub struct Backend {
    running: Option<Running>,
    #[cfg(test)]
    image_requests: std::cell::RefCell<Vec<(String, ImageSource)>>,
}

impl Backend {
    #[cfg(test)]
    pub fn offline() -> Self {
        Self { running: None, image_requests: Default::default() }
    }

    #[cfg(test)]
    pub fn take_image_requests(&self) -> Vec<(String, ImageSource)> {
        self.image_requests.take()
    }

    pub fn start(emitter: Emitter, refresh_seconds: u32) -> Self {
        let refresh = Arc::new(AtomicU32::new(refresh_seconds));
        let watch_app_load = Arc::new(AtomicBool::new(false));
        let watch_app_traffic = Arc::new(AtomicBool::new(false));
        let (measure_now, measure_requests) = channel();
        let (commands, command_queue) = channel();
        let (images, image_queue) = channel();
        std::thread::spawn({
            let (emitter, refresh) = (emitter.clone(), refresh.clone());
            let (watch_load, watch_traffic) = (watch_app_load.clone(), watch_app_traffic.clone());
            move || measure_loop(&emitter, &refresh, &watch_load, &watch_traffic, &measure_requests)
        });
        std::thread::spawn({
            let emitter = emitter.clone();
            move || Watcher::new(emitter).run(&command_queue)
        });
        std::thread::spawn({
            let emitter = emitter.clone();
            move || image_loop(&emitter, &image_queue)
        });
        Self {
            running: Some(Running {
                emitter,
                refresh_seconds: refresh,
                watch_app_load,
                watch_app_traffic,
                measure_now,
                commands,
                images,
            }),
            #[cfg(test)]
            image_requests: Default::default(),
        }
    }

    /// Erledigt `job` in einem eigenen Thread.
    pub fn run(&self, job: impl FnOnce(&Emitter) + Send + 'static) {
        if let Some(running) = &self.running {
            let emitter = running.emitter.clone();
            std::thread::spawn(move || job(&emitter));
        }
    }

    pub fn command(&self, command: Command) {
        if let Some(running) = &self.running {
            let _ = running.commands.send(command);
        }
    }

    pub fn request_image(&self, key: String, source: ImageSource) {
        let Some(running) = &self.running else {
            #[cfg(test)]
            self.image_requests.borrow_mut().push((key, source));
            return;
        };
        let _ = running.images.send((key, source));
    }

    pub fn set_refresh_seconds(&self, seconds: u32) {
        if let Some(running) = &self.running
            && running.refresh_seconds.swap(seconds, Ordering::Relaxed) != seconds
        {
            let _ = running.measure_now.send(());
        }
    }

    pub fn watch_app_load(&self, is_wanted: bool) {
        if let Some(running) = &self.running {
            running.watch_app_load.store(is_wanted, Ordering::Relaxed);
        }
    }

    pub fn watch_app_traffic(&self, is_wanted: bool) {
        if let Some(running) = &self.running {
            running.watch_app_traffic.store(is_wanted, Ordering::Relaxed);
        }
    }

    pub fn scan_start_menu(&self) {
        self.run(|emitter| {
            let shortcuts = shortcuts::start_menu();
            let items = apps::launch_items(&shortcuts);
            let launchers = apps::launchers(&items);
            emitter.emit(Event::StartMenu { launchers, games: library::scan(&shortcuts), items });
        });
    }
}

/// Führt aus, sobald `interval` seit dem letzten Mal vergangen ist.
struct Every {
    interval: Duration,
    last: Option<Instant>,
}

impl Every {
    fn seconds(seconds: u64) -> Self {
        Self { interval: Duration::from_secs(seconds), last: None }
    }

    fn is_due(&mut self) -> bool {
        let due = self.last.is_none_or(|last| last.elapsed() >= self.interval);
        if due {
            self.last = Some(Instant::now());
        }
        due
    }

    fn reset(&mut self) {
        self.last = None;
    }
}

/// Sammelt alle Messwerte. Auch für `--probe` benutzt.
pub struct Sampler {
    cpu: crate::platform::sensors::CpuSampler,
    network: crate::platform::sensors::NetworkSampler,
    gpu: crate::platform::gpu::GpuSampler,
    snapshot: Snapshot,
    disks_due: Every,
    batteries_due: Every,
}

impl Sampler {
    pub fn new() -> Self {
        use crate::platform::{gpu::GpuSampler, sensors};
        Self {
            cpu: sensors::CpuSampler::new(),
            network: sensors::NetworkSampler::default(),
            gpu: GpuSampler::new(),
            snapshot: Snapshot { system: sensors::system_info(), ..Snapshot::default() },
            disks_due: Every::seconds(30),
            batteries_due: Every::seconds(60),
        }
    }

    pub fn sample(&mut self) -> Snapshot {
        use crate::platform::sensors;
        self.snapshot.cpu = self.cpu.sample();
        self.snapshot.memory = sensors::memory();
        self.snapshot.network = self.network.sample();
        self.snapshot.gpus = self.gpu.sample();
        self.snapshot.system.uptime_seconds = sensors::uptime_seconds();
        if self.disks_due.is_due() {
            self.snapshot.disks = sensors::disks();
        }
        if self.batteries_due.is_due() {
            self.snapshot.batteries = sensors::batteries();
        }
        self.snapshot.clone()
    }
}

fn measure_loop(
    emitter: &Emitter,
    refresh_seconds: &AtomicU32,
    watch_app_load: &AtomicBool,
    watch_app_traffic: &AtomicBool,
    requests: &Receiver<()>,
) {
    // Der Ping darf bis zu zwei Sekunden dauern und läuft deshalb für sich.
    const NO_ANSWER: u32 = u32::MAX;
    let ping = Arc::new(AtomicU32::new(NO_ANSWER));
    std::thread::spawn({
        let ping = ping.clone();
        move || loop {
            ping.store(crate::platform::sensors::ping().unwrap_or(NO_ANSWER), Ordering::Relaxed);
            std::thread::sleep(Duration::from_secs(30));
        }
    });
    let mut sampler = Sampler::new();
    let mut app_load = AppLoadSampler::default();
    let mut app_traffic = AppTrafficSampler::default();
    // Kurzer erster Abstand, damit Auslastung und Datenrate sofort stimmen.
    std::thread::sleep(Duration::from_millis(300));
    let mut pause = Duration::from_millis(700);
    loop {
        let mut snapshot = sampler.sample();
        snapshot.ping_milliseconds = Some(ping.load(Ordering::Relaxed)).filter(|&value| value != NO_ANSWER);
        let cores = snapshot.cpu.logical_cores;
        snapshot.top_load = app_load.sample(watch_app_load.load(Ordering::Relaxed), cores);
        snapshot.top_traffic = app_traffic.sample(watch_app_traffic.load(Ordering::Relaxed));
        emitter.emit(Event::Measured(Box::new(snapshot)));
        if matches!(requests.recv_timeout(pause), Err(RecvTimeoutError::Disconnected)) {
            return;
        }
        pause = Duration::from_secs(u64::from(refresh_seconds.load(Ordering::Relaxed)));
    }
}

/// Beobachtet Vordergrundfenster, Medienprogramme, Ton und Zwischenablage und
/// führt Steuerbefehle aus.
struct Watcher {
    emitter: Emitter,
    game_process: Option<String>,
    clipboard_sequence: u32,
    last_media: Option<MediaApps>,
    last_audio: Option<AudioState>,
    last_volumes: Option<(Option<u8>, Option<u8>)>,
}

impl Watcher {
    fn new(emitter: Emitter) -> Self {
        Self {
            emitter,
            game_process: None,
            clipboard_sequence: 0,
            last_media: None,
            last_audio: None,
            last_volumes: None,
        }
    }

    fn run(&mut self, queue: &Receiver<Command>) {
        initialize_com();
        let mut foreground_due = Every::seconds(3);
        let mut media_due = Every::seconds(4);
        let mut audio_due = Every::seconds(4);
        // Spotify zeigt den neuen Titel nach einem Tastendruck erst verzögert.
        let mut media_rechecks: Vec<Instant> = Vec::new();
        loop {
            if foreground_due.is_due() {
                self.emitter.emit(Event::Foreground(processes::foreground()));
            }
            let now = Instant::now();
            let recheck = media_rechecks.iter().any(|&at| at <= now);
            media_rechecks.retain(|&at| at > now);
            if media_due.is_due() || recheck {
                self.publish_media();
            }
            if audio_due.is_due() {
                self.publish_audio();
            }
            self.check_clipboard();

            let pause = if media_rechecks.is_empty() { 1000 } else { 200 };
            let first = match queue.recv_timeout(Duration::from_millis(pause)) {
                Ok(command) => command,
                Err(RecvTimeoutError::Timeout) => continue,
                Err(RecvTimeoutError::Disconnected) => return,
            };
            let batch = latest_only(std::iter::once(first).chain(queue.try_iter()));
            for command in batch {
                if let Command::Media(_) = command {
                    media_rechecks = [250, 850, 1600].map(|ms| Instant::now() + Duration::from_millis(ms)).into();
                }
                if command == Command::Refresh {
                    media_due.reset();
                }
                audio_due.reset();
                self.execute(command);
            }
        }
    }

    fn execute(&mut self, command: Command) {
        match command {
            Command::SetVolume(direction, percent) => drop(audio::set_volume(direction, percent)),
            Command::SetMuted(direction, muted) => drop(audio::set_muted(direction, muted)),
            Command::SetDefaultDevice(id) => drop(audio::set_default_device(&id)),
            Command::SetAppVolume(process, percent) => drop(audio::set_application_volume(&process, percent)),
            Command::WatchGame(process) => self.game_process = process,
            Command::Media(key) => shell::send_media_key(match key {
                MediaCommand::Previous => MediaKey::Previous,
                MediaCommand::PlayPause => MediaKey::PlayPause,
                MediaCommand::Next => MediaKey::Next,
            }),
            Command::Discord(letter) => shell::send_discord_shortcut(processes::discord_window(), letter),
            Command::CopyText(text) => drop(clipboard::write_text(&text)),
            // Gerät oder Lautstärke können sich inzwischen geändert haben.
            Command::Refresh => self.last_audio = None,
        }
    }

    fn publish_media(&mut self) {
        let media = processes::media_apps();
        if self.last_media.as_ref() != Some(&media) {
            self.last_media = Some(media.clone());
            self.emitter.emit(Event::Media(media));
        }
    }

    fn publish_audio(&mut self) {
        let state = audio::state();
        if self.last_audio.as_ref() != Some(&state) {
            self.last_audio = Some(state.clone());
            self.emitter.emit(Event::Audio(Box::new(state)));
        }
        let spotify_runs = self.last_media.as_ref().is_some_and(|media| media.spotify.running);
        let spotify = spotify_runs.then(|| audio::application_volume("Spotify.exe")).flatten();
        let game = self.game_process.as_deref().and_then(audio::application_volume);
        if self.last_volumes != Some((spotify, game)) {
            self.last_volumes = Some((spotify, game));
            self.emitter.emit(Event::AppVolumes { spotify, game });
        }
    }

    fn check_clipboard(&mut self) {
        let sequence = clipboard::sequence_number();
        if sequence != self.clipboard_sequence {
            self.clipboard_sequence = sequence;
            if let Some(text) = clipboard::read_text() {
                self.emitter.emit(Event::ClipboardText(text));
            }
        }
    }
}

/// Beim Ziehen eines Reglers zählt nur der letzte Wert je Ziel.
fn latest_only(commands: impl Iterator<Item = Command>) -> Vec<Command> {
    let mut result: Vec<Command> = Vec::new();
    for command in commands {
        result.retain(|earlier| match (earlier, &command) {
            (Command::SetVolume(a, _), Command::SetVolume(b, _)) => a != b,
            (Command::SetAppVolume(a, _), Command::SetAppVolume(b, _)) => a != b,
            _ => true,
        });
        result.push(command);
    }
    result
}

fn image_loop(emitter: &Emitter, queue: &Receiver<(String, ImageSource)>) {
    while let Ok((key, source)) = queue.recv() {
        emitter.emit(Event::Image { image: load_image(&source), key });
    }
}

pub fn load_image(source: &ImageSource) -> Option<Image> {
    match source {
        ImageSource::Program(paths) => paths.iter().find_map(|path| icons::of_file(path)),
        ImageSource::Favicon(page) => web::favicon(page).and_then(|bytes| decode_image(&bytes, 64)),
        ImageSource::Artwork { title, artist } => {
            crate::services::spotify::find_artwork(title, artist).and_then(|bytes| decode_image(&bytes, 256))
        }
    }
}

/// Liest ein Bild und verkleinert es auf höchstens `limit` Pixel Kantenlänge.
pub fn decode_image(bytes: &[u8], limit: u32) -> Option<Image> {
    let mut reader = image::ImageReader::new(std::io::Cursor::new(bytes)).with_guessed_format().ok()?;
    let mut limits = image::Limits::default();
    limits.max_image_width = Some(12_000);
    limits.max_image_height = Some(12_000);
    reader.limits(limits);
    let mut picture = reader.decode().ok()?;
    if picture.width() > limit || picture.height() > limit {
        picture = picture.resize(limit, limit, image::imageops::FilterType::Triangle);
    }
    let rgba = picture.to_rgba8();
    Some(Image { width: rgba.width() as usize, height: rgba.height() as usize, rgba: rgba.into_raw() })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dragging_a_slider_keeps_only_the_last_value() {
        let output = Direction::Output;
        let batch = latest_only(
            [
                Command::SetVolume(output, 10),
                Command::SetMuted(output, true),
                Command::SetVolume(output, 20),
                Command::SetVolume(Direction::Input, 5),
            ]
            .into_iter(),
        );
        assert_eq!(
            batch,
            [Command::SetMuted(output, true), Command::SetVolume(output, 20), Command::SetVolume(Direction::Input, 5)]
        );
    }

    #[test]
    fn decodes_and_shrinks_images() {
        let image = decode_image(include_bytes!("../../assets/logo.png"), 64).unwrap();
        assert_eq!((image.width, image.height), (64, 64));
        assert!(decode_image(b"kein Bild", 64).is_none());
    }

    /// Zwei Messungen über die echten Threads.
    #[test]
    fn measures_in_the_background() {
        let (sender, receiver) = channel();
        let backend = Backend::start(Emitter::new(sender, Arc::new(|| {})), 1);
        let mut snapshots = Vec::new();
        while snapshots.len() < 2 {
            if let Event::Measured(snapshot) = receiver.recv_timeout(Duration::from_secs(10)).unwrap() {
                snapshots.push(snapshot);
            }
        }
        drop(backend);
        assert!(!snapshots[1].disks.is_empty());
        assert!(snapshots[1].memory.total > 0);
    }
}
