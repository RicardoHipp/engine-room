//! Zeichnet jede Ansicht ohne Fenster nach `target/ansichten/*.png`. Das prüft
//! auf Abstürze und erlaubt den Blick auf jede Seite.

use std::path::PathBuf;

use egui::{Event as Input, Key, Modifiers, PointerButton, Pos2, RawInput, Rect, pos2, vec2};
use egui_software_backend::{BufferMutRef, ColorFieldOrder, EguiSoftwareRender};

use super::{Screen, Target};
use crate::app::arranging::Arrangement;
use crate::app::backend::{Backend, Event, load_image};
use crate::app::sidebot::TRANSLATION_LANGUAGES;
use crate::app::{ActiveGame, Dashboard, Dialog, HistoryKind, Section, SettingsTab, WeatherState};
use crate::model::cards::Card;
use crate::model::metrics::{
    AppLoad, AppTraffic, Cpu, DeviceBattery, Disk, Gpu, LinkKind, Memory, Network, Snapshot, SystemInfo,
};
use crate::model::settings::{BrowserShortcut, MAX_FONT_SIZE};
use crate::model::texts::MISSING;
use crate::platform::audio::{AudioState, Device, Endpoint};
use crate::platform::network_rights::TrafficAccess;
use crate::platform::processes::{MediaApp, MediaApps};
use crate::platform::sensors::LocalTime;
use crate::platform::shortcuts;
use crate::services::claude::{ClaudeError, Limit, Period, Reset};
use crate::services::sidebot::{Message, Source};
use crate::services::weather::{Day, Hour, Weather};
use crate::services::{apps, library};

struct Stage {
    app: Dashboard,
    screen: Screen,
    context: egui::Context,
    renderer: EguiSoftwareRender,
    size: (usize, usize),
    pixels: Vec<u32>,
    time: f64,
    folder: PathBuf,
}

impl Drop for Stage {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.folder);
    }
}

impl Stage {
    /// Alle Karten in der Grundreihenfolge, damit feste Klickpunkte stimmen.
    fn new(name: &str, size: (usize, usize)) -> Self {
        let mut stage = Self::first_start(name, size);
        Arrangement::default().store(&mut stage.app.preferences);
        stage
    }

    /// Die Ansicht, mit der das Programm beim ersten Mal aufgeht.
    fn first_start(name: &str, size: (usize, usize)) -> Self {
        let folder = std::env::temp_dir().join(format!("dashboard-ansicht-{name}-{}", std::process::id()));
        std::fs::create_dir_all(&folder).unwrap();
        let mut app = Dashboard::new(&folder, Backend::offline());
        app.view.dialog = None;
        app.preferences.onboarding_complete = true;
        fill(&mut app);
        Self {
            app,
            screen: Screen::default(),
            context: egui::Context::default(),
            renderer: EguiSoftwareRender::new(ColorFieldOrder::Bgra),
            size,
            pixels: vec![0; size.0 * size.1],
            time: 0.0,
            folder,
        }
    }

    fn frame(&mut self, events: Vec<Input>) {
        self.time += 0.1;
        let modifiers = events.iter().find_map(|event| match event {
            Input::Key { modifiers, .. } => Some(*modifiers),
            _ => None,
        });
        let input = RawInput {
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(self.size.0 as f32, self.size.1 as f32))),
            time: Some(self.time),
            events,
            focused: true,
            modifiers: modifiers.unwrap_or_default(),
            ..RawInput::default()
        };
        let output = self.context.run_ui(input, |ui| self.screen.show(&mut self.app, ui));
        let primitives = self.context.tessellate(output.shapes, output.pixels_per_point);
        self.pixels.fill(0);
        let mut target = BufferMutRef::new(bytemuck::cast_slice_mut(&mut self.pixels), self.size.0, self.size.1);
        self.renderer.render(&mut target, &primitives, &output.textures_delta, output.pixels_per_point);
    }

    /// Einige Bilder, bis Größen und Schriften feststehen; dann speichern.
    fn save(&mut self, name: &str) {
        for _ in 0..4 {
            self.frame(Vec::new());
        }
        let folder = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("target/ansichten");
        std::fs::create_dir_all(&folder).unwrap();
        let rgb: Vec<u8> = self.pixels.iter().flat_map(|p| [(p >> 16) as u8, (p >> 8) as u8, *p as u8]).collect();
        let image = image::RgbImage::from_raw(self.size.0 as u32, self.size.1 as u32, rgb).unwrap();
        image.save(folder.join(format!("{name}.png"))).unwrap();
    }

    fn click(&mut self, position: Pos2) {
        self.frame(vec![Input::PointerMoved(position)]);
        for pressed in [true, false] {
            let modifiers = Modifiers::NONE;
            self.frame(vec![Input::PointerButton {
                pos: position,
                button: PointerButton::Primary,
                pressed,
                modifiers,
            }]);
        }
        self.frame(Vec::new());
    }

    fn press(&mut self, key: Key, modifiers: Modifiers) {
        let event = Input::Key { key, physical_key: None, pressed: true, repeat: false, modifiers };
        self.frame(vec![event]);
        self.frame(Vec::new());
    }
}

/// Beispielwerte für jede Kachel; Startmenü und Symbole kommen vom echten PC.
fn fill(app: &mut Dashboard) {
    const GB: u64 = 1024 * 1024 * 1024;
    let load = |index: usize| ((index * 37) % 100) as f32;
    let limit = |period, used_percent, date, hour| Limit {
        period,
        used_percent,
        reset: Some(Reset { date, year: Some(2027), hour, minute: 50 }),
    };
    app.data.claude.limits = vec![
        limit(Period::FiveHours, 12.0, None, 12),
        limit(Period::Week, 28.0, Some((1, 3)), 2),
        limit(Period::ModelWeek("Fable".into()), 91.0, Some((1, 3)), 2),
    ];
    app.data.claude.read_at = Some(LocalTime { hour: 8, minute: 41, ..LocalTime::default() });
    app.data.snapshot = Snapshot {
        cpu: Cpu {
            name: "AMD Ryzen 7 5800X3D 8-Core Processor".into(),
            logical_cores: 16,
            load: 34.0,
            per_core: (0..16).map(load).collect(),
            ..Cpu::default()
        },
        top_load: Some(
            [("Google Chrome", 12.4), ("Windows-Dienste", 6.1), ("Discord", 3.0), ("Steam", 1.2), ("Engine Room", 0.2)]
                .map(|(name, percent)| AppLoad { name: name.into(), percent })
                .into(),
        ),
        memory: Memory { total: 32 * GB, available: 12 * GB },
        top_traffic: Some(
            [("Google Chrome", 8.4e6, 0.3e6), ("Steam", 3.1e6, 0.05e6), ("Windows-Dienste", 0.2e6, 0.4e6)]
                .map(|(name, received_per_second, sent_per_second)| AppTraffic {
                    name: name.into(),
                    received_per_second,
                    sent_per_second,
                })
                .into(),
        ),
        network: Some(Network {
            interface: "Ethernet 2,5GBit".into(),
            kind: LinkKind::Lan,
            received_per_second: Some(12_400_000.0),
            sent_per_second: Some(830_000.0),
        }),
        ping_milliseconds: Some(14),
        gpus: vec![Gpu {
            vendor: "NVIDIA".into(),
            model: "NVIDIA GeForce RTX 4070 Ti".into(),
            load: Some(61.0),
            temperature: Some(57.0),
            memory_used: Some(5 * GB),
            memory_total: Some(12 * GB),
            core_clock: Some(2610),
            memory_clock: Some(10501),
        }],
        disks: [("C:", 89), ("D:", 41), ("E:", 97), ("Z:", 12)]
            .map(|(mount, used)| Disk { mount: mount.into(), total: 1000 * GB, free: (100 - used) * 10 * GB })
            .to_vec(),
        batteries: Vec::new(),
        system: SystemInfo {
            host_name: "BEISPIEL-PC".into(),
            os_name: "Microsoft Windows 11 Pro".into(),
            os_version: "10.0.26300".into(),
            architecture: "x64".into(),
            uptime_seconds: 93_784,
        },
    };
    app.data.measured = true;
    for index in 0..70 {
        app.data.cpu_history.push(30.0 + 25.0 * (index as f32 / 6.0).sin());
        app.data.memory_history.push(60.0 + index as f32 / 10.0);
        app.data.gpu_history.push(load(index));
    }
    let device = |id: &str, name: &str| Device { id: id.into(), name: name.into() };
    app.data.audio = Some(AudioState {
        output: Some(Endpoint { id: "a".into(), volume: 42, muted: false }),
        input: Some(Endpoint { id: "m".into(), volume: 80, muted: true }),
        output_devices: vec![device("a", "Monitor (NVIDIA High Definition Audio)"), device("b", "Kopfhörer")],
        input_devices: vec![device("m", "Mikrofon (USB Audio Device)")],
    });
    app.data.media = MediaApps {
        spotify: MediaApp { running: true, window_title: "Daft Punk - One More Time".into(), ..MediaApp::default() },
        discord: MediaApp {
            running: true,
            window_title: "#allgemein | Beispiel - Discord".into(),
            ..MediaApp::default()
        },
    };
    app.data.spotify_volume = Some(65);
    app.preferences.weather_location = Some("Hamburg".into());
    app.data.weather = WeatherState::Ready(Weather {
        city: "Hamburg".into(),
        temperature: 3.4,
        code: 2,
        wind_speed: 12.0,
        current_time: "2026-12-29T14:15".into(),
        days: [("2026-12-29", 2), ("2026-12-30", 61), ("2026-12-31", 71), ("2027-01-01", 95)]
            .map(|(date, code)| Day { date: date.into(), code, high: 5.0, low: -2.0, rain_probability: 40.0 })
            .to_vec(),
        hours: (0..24)
            .map(|hour| Hour {
                time: format!("2026-12-29T{hour:02}:00"),
                temperature: Some(f64::from(hour) / 4.0),
                code: 3,
                rain_probability: 10.0,
            })
            .collect(),
    });
    for text in ["https://example.org", "Einkaufsliste: Milch, Brot, Butter und noch vieles mehr", "cargo test"] {
        app.handle(Event::ClipboardText(text.into()));
    }
    app.preferences.browser_shortcuts =
        [("YouTube", "youtube.com"), ("GitHub", "github.com"), ("ioBroker", "iobroker.net")]
            .map(|(title, url)| BrowserShortcut { title: title.into(), url: url.into() })
            .to_vec();
}

/// Echte Startmenü-Einträge samt Symbolen, ohne Netz.
fn load_start_menu(stage: &mut Stage) {
    let shortcuts = shortcuts::start_menu();
    let items = apps::launch_items(&shortcuts);
    let launchers = apps::launchers(&items);
    let favorites = items.iter().filter(|item| item.is_app).take(6).map(|item| item.id.clone()).collect();
    stage.app.preferences.quick_app_favorites = favorites;
    stage.app.handle(Event::StartMenu { launchers, games: library::scan(&shortcuts), items });
}

fn load_images(stage: &mut Stage) {
    stage.frame(Vec::new());
    stage.frame(Vec::new());
    for (key, source) in stage.app.backend.take_image_requests() {
        if !key.starts_with("web:") && !key.starts_with("cover:") {
            stage.app.handle(Event::Image { image: load_image(&source), key });
        }
    }
}

const TABLET: (usize, usize) = (1920, 1200);

#[test]
fn dashboard_in_every_style() {
    let mut stage = Stage::new("stile", TABLET);
    load_start_menu(&mut stage);
    load_images(&mut stage);
    stage.save("dashboard");
    stage.app.preferences.appearance_mode = Some("light".into());
    stage.save("hell");
    stage.app.preferences.design_system = Some("glass".into());
    stage.save("glas-hell");
    stage.app.preferences.appearance_mode = None;
    stage.save("glas");
    stage.app.preferences.design_system = None;
    stage.app.preferences.theme = Some("graphite".into());
    stage.app.preferences.right_menu_style = Some("classic".into());
    stage.app.preferences.language = Some("en".into());
    stage.app.preferences.font_size = Some(18);
    stage.app.settings_changed();
    stage.app.data.snapshot.batteries = vec![
        DeviceBattery { name: "Maus".into(), percent: 12, charging: false },
        DeviceBattery { name: "Tastatur".into(), percent: 80, charging: true },
    ];
    let second = stage.app.data.snapshot.gpus[0].clone();
    stage.app.data.snapshot.gpus.push(second);
    stage.app.preferences.gpu_display_mode = Some("both".into());
    stage.save("englisch-graphit-gross");
}

#[test]
fn dashboard_in_other_sizes_and_states() {
    for (name, size) in [("klein", (820, 1100)), ("quer", (1280, 720)), ("ultrabreit", (3440, 1440))] {
        let mut stage = Stage::new(name, size);
        stage.save(&format!("groesse-{name}"));
    }
    let mut stage = Stage::new("leer", TABLET);
    let folder = stage.folder.join("leer");
    stage.app = Dashboard::new(&folder, Backend::offline());
    stage.app.view.dialog = None;
    stage.save("startbild");
    stage.app.data.measured = true;
    stage.save("ohne-daten");

    let mut stage = Stage::new("spiel", TABLET);
    stage.app.data.game = Some(ActiveGame {
        name: "Portal 2".into(),
        process_id: 1,
        process_name: "portal2.exe".into(),
        path: r"C:\Windows\explorer.exe".into(),
    });
    stage.app.data.game_volume = Some(70);
    stage.app.preferences.hidden_cards =
        [Card::Clipboard, Card::Batteries, Card::Discord].map(|c| c.key().into()).to_vec();
    stage.app.preferences.card_elements.insert("cpu-cores".into(), false);
    stage.app.preferences.card_elements.insert("launchers".into(), false);
    stage.app.preferences.card_elements.insert("audio-devices".into(), false);
    load_images(&mut stage);
    stage.save("spielmodus");
}

const SETTINGS_TABS: [SettingsTab; 8] = [
    SettingsTab::General,
    SettingsTab::Appearance,
    SettingsTab::Cards,
    SettingsTab::Quick,
    SettingsTab::Warnings,
    SettingsTab::Performance,
    SettingsTab::Connections,
    SettingsTab::Updates,
];

#[test]
fn every_settings_page() {
    let mut stage = Stage::new("einstellungen", TABLET);
    load_start_menu(&mut stage);
    for english in [false, true] {
        stage.app.preferences.language = Some(if english { "en" } else { "de" }.into());
        stage.app.settings_changed();
        for tab in SETTINGS_TABS {
            stage.app.open(Dialog::Settings(tab));
            let language = if english { "en" } else { "de" };
            stage.save(&format!("einstellungen-{tab:?}-{language}").to_lowercase());
        }
    }
}

const DIALOGS: [(&str, Dialog); 17] = [
    ("menue", Dialog::Menu),
    ("bereiche", Dialog::Sections),
    ("stil", Dialog::Styles),
    ("verlauf", Dialog::History(HistoryKind::Cpu)),
    ("wetter", Dialog::Forecast),
    ("bibliothek", Dialog::Library),
    ("schnellstarter", Dialog::QuickLauncher),
    ("sidebot-einstellungen", Dialog::SideBotSettings),
    ("update", Dialog::Update),
    ("danke", Dialog::Thanks),
    ("verkehr", Dialog::AppTraffic),
    ("willkommen", Dialog::Welcome),
    ("tutorial-1", Dialog::Tutorial(0)),
    ("tutorial-2", Dialog::Tutorial(1)),
    ("tutorial-3", Dialog::Tutorial(2)),
    ("tutorial-4", Dialog::Tutorial(3)),
    ("tutorial-5", Dialog::Tutorial(4)),
];

#[test]
fn every_dialog() {
    let mut stage = Stage::new("dialoge", TABLET);
    load_start_menu(&mut stage);
    load_images(&mut stage);
    stage.app.data.update = Some(Ok(Some("2.0.0".into())));
    for (name, dialog) in DIALOGS {
        stage.app.open(dialog);
        stage.save(&format!("fenster-{name}"));
    }
    stage.app.start_arranging();
    let arranging = stage.app.view.arranging.as_mut().unwrap();
    arranging.hide(Card::Clipboard);
    stage.save("anordnen");
}

/// Die CPU-Kachel vom kleinen Notebook bis zum großen Server.
#[test]
fn any_number_of_cores() {
    let mut stage = Stage::new("kerne", (1728, 1056));
    for font_size in [14, MAX_FONT_SIZE] {
        stage.app.preferences.font_size = Some(font_size);
        stage.app.settings_changed();
        for count in [2, 4, 6, 12, 16, 24, 28, 64, 128, 256] {
            let cpu = &mut stage.app.data.snapshot.cpu;
            cpu.logical_cores = count;
            cpu.per_core = (0..count).map(|index| ((index * 37) % 100) as f32).collect();
            stage.save(&format!("kerne-{font_size}-{count:03}"));
        }
    }
}

/// Alles noch einmal in der größten Schrift, in der Größe eines Fensters.
#[test]
fn everything_with_the_largest_font() {
    let mut stage = Stage::new("schrift", (1728, 1056));
    stage.app.preferences.font_size = Some(MAX_FONT_SIZE);
    stage.app.settings_changed();
    load_start_menu(&mut stage);
    load_images(&mut stage);
    stage.save("schrift22-dashboard");
    stage.app.data.update = Some(Ok(Some("2.0.0".into())));
    for (name, dialog) in DIALOGS {
        stage.app.open(dialog);
        stage.save(&format!("schrift22-{name}"));
    }
    for tab in SETTINGS_TABS {
        stage.app.open(Dialog::Settings(tab));
        stage.save(&format!("schrift22-einstellungen-{tab:?}").to_lowercase());
    }
    stage.app.view.dialog = None;
    for section in [Section::SideBot, Section::SideBrows] {
        stage.app.show_section(section);
        stage.app.sidebot.translator.open = true;
        stage.save(&format!("schrift22-{section:?}").to_lowercase());
    }
    stage.app.start_arranging();
    stage.app.view.arranging.as_mut().unwrap().hide(Card::Clipboard);
    stage.save("schrift22-anordnen");
}

/// Öffnet alles auf Englisch; dabei darf kein deutscher Text übrig bleiben.
#[test]
fn nothing_stays_german_in_english() {
    let mut stage = Stage::new("englisch", TABLET);
    stage.app.preferences.language = Some("en".into());
    load_start_menu(&mut stage);
    stage.app.settings_changed();
    stage.app.data.snapshot.batteries = vec![
        DeviceBattery { name: "Computer-Akku".into(), percent: 12, charging: false },
        DeviceBattery { name: "Computer-Akku".into(), percent: 80, charging: true },
    ];
    stage.app.data.update = Some(Ok(Some("2.0.0".into())));
    stage.frame(Vec::new());
    for classic in [false, true] {
        stage.app.preferences.right_menu_style = Some(if classic { "classic" } else { "hamburger" }.into());
        stage.save("englisch-dashboard");
    }
    for (name, dialog) in DIALOGS {
        stage.app.open(dialog);
        stage.save(&format!("englisch-{name}"));
    }
    stage.app.open(Dialog::AppTraffic);
    for access in [TrafficAccess::Missing, TrafficAccess::NeedsSignIn] {
        stage.app.view.traffic_access = access;
        stage.save(&format!("englisch-verkehr-{access:?}").to_lowercase());
    }
    for section in [Section::SideBot, Section::SideBrows] {
        stage.app.show_section(section);
        stage.app.sidebot.translator.open = true;
        stage.save(&format!("englisch-{section:?}").to_lowercase());
    }
    stage.app.show_section(Section::Dashboard);
    stage.app.data.media = MediaApps::default();
    stage.app.data.weather = WeatherState::NoCity;
    stage.app.data.clipboard.clear();
    stage.app.preferences.browser_shortcuts.clear();
    stage.app.data.snapshot.network = None;
    stage.app.data.snapshot.ping_milliseconds = None;
    stage.app.data.snapshot.batteries.clear();
    stage.app.start_arranging();
    stage.save("englisch-leer");
    let missing: Vec<String> = MISSING.lock().unwrap().iter().filter(|text| !is_neutral(text)).cloned().collect();
    assert!(missing.is_empty(), "ohne englische Fassung:\n{}", missing.join("\n"));
}

/// Namen, die in beiden Sprachen gleich heißen.
fn is_neutral(text: &str) -> bool {
    text.is_empty()
        || super::theme::COLOR_PROFILES.iter().any(|profile| profile.name == text)
        || [
            "App",
            "CPU",
            "Audio",
            "Spotify",
            "Discord",
            "System",
            "Dashboard",
            "Updates",
            "Version",
            "Stream",
            "Design",
            "Launcher",
            "Name",
            "Online",
            "Deafen",
            "Text",
            "Maus",
            "Tastatur",
        ]
        .contains(&text)
}

#[test]
fn sidebot_and_sidebrows() {
    let mut stage = Stage::new("bereiche", TABLET);
    stage.app.show_section(Section::SideBot);
    stage.save("sidebot-leer");
    stage.app.sidebot.new_chat();
    let chat = &mut stage.app.sidebot.store.chats[0];
    chat.title = "Warum ist mein PC laut?".into();
    chat.messages = vec![
        Message::user("Warum ist mein PC laut?"),
        Message {
            from_assistant: true,
            content: "Die Grafikkarte ist zu 61 % ausgelastet. ".repeat(12),
            sources: vec![Source { title: "Beispielquelle".into(), url: "https://example.org".into() }],
        },
    ];
    stage.app.sidebot.waiting = Some((stage.app.sidebot.active_chat, "Ich frage OpenAI …".into()));
    stage.app.sidebot.translator.open = true;
    stage.app.sidebot.translator.source = "Guten Morgen".into();
    stage.app.sidebot.translator.result = "Good morning".into();
    stage.app.sidebot.translator.to = TRANSLATION_LANGUAGES.iter().position(|name| *name == "Englisch").unwrap();
    stage.save("sidebot-chat");
    stage.app.show_section(Section::SideBrows);
    stage.save("sidebrows");
    assert!(stage.screen.web_area.is_some());
    stage.app.open(Dialog::Sections);
    stage.save("sidebrows-verdeckt");
    assert!(stage.screen.web_area.is_none());
}

#[test]
fn clicks_and_keys_reach_the_right_place() {
    let mut stage = Stage::new("bedienung", TABLET);
    stage.save("bedienung");
    let target = |stage: &Stage, target| stage.screen.targets[&target].center();

    let menu = target(&stage, Target::MenuButton);
    stage.click(menu);
    assert_eq!(stage.app.view.dialog, Some(Dialog::Menu));
    // Klick neben das Menü schließt es.
    stage.click(pos2(1500.0, 600.0));
    assert_eq!(stage.app.view.dialog, None);
    let sections = target(&stage, Target::SectionButton);
    stage.click(sections);
    assert_eq!(stage.app.view.dialog, Some(Dialog::Sections));
    stage.press(Key::Escape, Modifiers::NONE);
    assert_eq!(stage.app.view.dialog, None);

    stage.press(Key::K, Modifiers::COMMAND);
    assert_eq!(stage.app.view.dialog, Some(Dialog::QuickLauncher));
    stage.frame(vec![Input::Text("git".into())]);
    stage.frame(Vec::new());
    assert_eq!(stage.app.view.search, "git", "Suchfeld braucht sofort den Fokus");
    stage.press(Key::Escape, Modifiers::NONE);
    assert_eq!(stage.app.view.dialog, None);

    stage.app.show_section(Section::SideBot);
    stage.frame(Vec::new());
    stage.context.memory_mut(|memory| memory.request_focus(egui::Id::new("sidebot-eingabe")));
    stage.frame(Vec::new());
    stage.frame(vec![Input::Text("Hallo".into())]);
    stage.press(Key::Enter, Modifiers::SHIFT);
    stage.frame(vec![Input::Text("Welt".into())]);
    stage.press(Key::Enter, Modifiers::NONE);
    assert_eq!(stage.app.sidebot.active().unwrap().messages[0].content, "Hallo\nWelt");
    assert!(stage.app.sidebot.waiting.is_some());
}

#[test]
fn dragging_a_card_moves_it() {
    let mut stage = Stage::new("ziehen", TABLET);
    stage.app.start_arranging();
    stage.save("ziehen-vorher");
    let before = stage.app.view.arranging.as_ref().unwrap().draft.slots["cpu-card"];
    let from = stage.screen.targets[&Target::CpuCard].center();
    let to = stage.screen.targets[&Target::QuickAppsCard].center();
    let button = |pos, pressed| Input::PointerButton {
        pos,
        button: PointerButton::Primary,
        pressed,
        modifiers: Modifiers::NONE,
    };
    stage.frame(vec![Input::PointerMoved(from)]);
    stage.frame(vec![button(from, true)]);
    for step in 1..=5 {
        stage.frame(vec![Input::PointerMoved(from.lerp(to, step as f32 / 5.0))]);
    }
    stage.save("ziehen-waehrend");
    stage.frame(vec![button(to, false)]);
    stage.frame(Vec::new());
    let after = stage.app.view.arranging.as_ref().unwrap().draft.slots["cpu-card"];
    assert_ne!(before, after);
    stage.app.finish_arranging();
    assert_eq!(stage.app.preferences.card_slots["cpu-card"], after);
    stage.save("ziehen-nachher");
}

fn pointer_button(pos: Pos2, button: PointerButton, pressed: bool) -> Input {
    Input::PointerButton { pos, button, pressed, modifiers: Modifiers::NONE }
}

#[test]
fn weather_settings_open_at_the_city() {
    let mut stage = Stage::new("wetter-ort", TABLET);
    load_start_menu(&mut stage);
    stage.app.open_weather_settings();
    stage.save("einstellungen-wetter-ort");
    stage.frame(vec![Input::Text("Hamburg".into())]);
    assert_eq!(stage.app.view.weather_input, "Hamburg");
}

#[test]
fn right_click_removes_a_card() {
    let mut stage = Stage::new("rechtsklick", TABLET);
    load_start_menu(&mut stage);
    stage.save("rechtsklick-vorher");
    // Die Schnellstarter bestehen fast nur aus Knöpfen; auch dort muss es gehen.
    for (target, card) in [(Target::CpuCard, Card::Cpu), (Target::QuickAppsCard, Card::QuickApps)] {
        let at = stage.screen.targets[&target].center();
        stage.frame(vec![Input::PointerMoved(at)]);
        stage.frame(vec![pointer_button(at, PointerButton::Secondary, true)]);
        stage.frame(vec![pointer_button(at, PointerButton::Secondary, false)]);
        stage.save(&format!("rechtsklick-{}", card.key()));
        assert!(egui::Popup::is_any_open(&stage.context));
        assert!(!stage.app.preferences.is_card_hidden(card.key()), "erst der Menüpunkt entfernt");
        stage.click(at + vec2(40.0, 24.0));
        assert!(stage.app.preferences.is_card_hidden(card.key()));
        assert!(!egui::Popup::is_any_open(&stage.context));
    }
    stage.save("rechtsklick-nachher");
}

#[test]
fn right_click_starts_arranging() {
    let mut stage = Stage::new("rechtsklick-verschieben", TABLET);
    stage.save("rechtsklick-verschieben");
    let at = stage.screen.targets[&Target::CpuCard].center();
    stage.frame(vec![Input::PointerMoved(at)]);
    stage.frame(vec![pointer_button(at, PointerButton::Secondary, true)]);
    stage.frame(vec![pointer_button(at, PointerButton::Secondary, false)]);
    stage.save("rechtsklick-verschieben");
    stage.click(at + vec2(40.0, 66.0));
    assert!(stage.app.view.arranging.as_ref().is_some_and(|arranging| !arranging.is_direct));
    assert!(!stage.app.preferences.is_card_hidden("cpu-card"));
}

/// Zieht mit gedrückter linker Taste; `during` läuft vor dem Loslassen.
fn drag(stage: &mut Stage, from: Pos2, to: Pos2, during: impl FnOnce(&mut Stage)) {
    stage.frame(vec![Input::PointerMoved(from)]);
    stage.frame(vec![pointer_button(from, PointerButton::Primary, true)]);
    for step in 1..=5 {
        stage.frame(vec![Input::PointerMoved(from.lerp(to, step as f32 / 5.0))]);
    }
    during(stage);
    stage.frame(vec![pointer_button(to, PointerButton::Primary, false)]);
    stage.frame(Vec::new());
}

#[test]
fn cards_can_be_dragged_directly() {
    let mut stage = Stage::new("direkt-ziehen", TABLET);
    // Mit einer ausgeblendeten Karte gibt es mehrere freie Plätze.
    stage.app.hide_card(Card::Clipboard);
    stage.save("direkt-vorher");

    // Der Lautstärkeregler gehört weiter sich selbst.
    drag(&mut stage, pos2(524.0, 1021.0), pos2(624.0, 1021.0), |stage| {
        stage.save("direkt-regler");
        assert!(stage.app.view.arranging.is_none());
    });
    assert!(stage.app.preferences.card_slots.is_empty());

    let start = stage.screen.targets[&Target::CpuCard].center();
    let last_cell = pos2(1800.0, 1050.0);
    drag(&mut stage, start, last_cell, |stage| stage.save("direkt-waehrend"));
    assert!(stage.app.view.arranging.is_none());
    stage.save("direkt-nachher");
    assert_eq!(stage.app.preferences.card_slots["cpu-card"], 19);
    assert!(stage.screen.targets[&Target::CpuCard].contains(last_cell), "die Karte bleibt in der Lücke liegen");

    // Eine breite Karte an der rechten Hälfte gefasst und dort losgelassen bleibt, wo sie ist.
    let before = stage.app.preferences.card_slots.clone();
    let game = stage.screen.targets[&Target::GameCard];
    let right = pos2(game.right() - 60.0, game.bottom() - 12.0);
    drag(&mut stage, right, right - vec2(30.0, 0.0), |_| {});
    assert_eq!(stage.app.preferences.card_slots, before);
    assert!(stage.app.view.arranging.is_none());

    // Ein Klick verschiebt nichts.
    stage.click(stage.screen.targets[&Target::CpuCard].center());
    assert_eq!(stage.app.preferences.card_slots, before);
}

/// Beim Loslassen verschwindet der Finger im selben Bild.
#[test]
fn cards_can_be_dragged_with_a_finger() {
    let mut stage = Stage::new("finger-ziehen", TABLET);
    stage.app.hide_card(Card::Clipboard);
    stage.save("finger-vorher");
    let from = stage.screen.targets[&Target::CpuCard].center();
    let to = pos2(1800.0, 1050.0);
    let touch =
        |phase, pos| Input::Touch { device_id: egui::TouchDeviceId(1), id: egui::TouchId(1), phase, pos, force: None };
    stage.frame(vec![
        touch(egui::TouchPhase::Start, from),
        Input::PointerMoved(from),
        pointer_button(from, PointerButton::Primary, true),
    ]);
    for step in 1..=5 {
        let at = from.lerp(to, step as f32 / 5.0);
        stage.frame(vec![touch(egui::TouchPhase::Move, at), Input::PointerMoved(at)]);
    }
    assert!(stage.app.view.arranging.is_some());
    stage.frame(vec![
        touch(egui::TouchPhase::End, to),
        pointer_button(to, PointerButton::Primary, false),
        Input::PointerGone,
    ]);
    stage.frame(Vec::new());
    assert!(stage.app.view.arranging.is_none(), "das Ziehen muss enden");
    assert_eq!(stage.app.preferences.card_slots["cpu-card"], 19);
}

#[test]
fn dragging_leaves_other_cards_alone() {
    let mut stage = Stage::new("ruhige-karten", TABLET);
    stage.app.hide_card(Card::Clipboard);
    stage.save("ruhig-vorher");
    let start = stage.screen.targets[&Target::CpuCard].center();
    drag(&mut stage, start, pos2(1800.0, 1050.0), |_| {});
    stage.save("ruhig-nachher");
    let slots = &stage.app.preferences.card_slots;
    // Plätze wie vor dem Ziehen zu sehen; daneben war der letzte Platz der zweiten Zeile frei.
    for (card, slot) in
        [("memory-card", 1), ("game-card", 5), ("system-card", 10), ("disk-card", 12), ("weather-card", 15)]
    {
        assert_eq!(slots[card], slot, "{card}");
    }
}

fn right_click(stage: &mut Stage, at: Pos2) {
    stage.frame(vec![Input::PointerMoved(at)]);
    stage.frame(vec![pointer_button(at, PointerButton::Secondary, true)]);
    stage.frame(vec![pointer_button(at, PointerButton::Secondary, false)]);
    stage.frame(Vec::new());
}

#[test]
fn right_click_adds_a_card() {
    let mut stage = Stage::new("karte-hinzufuegen", TABLET);
    stage.app.hide_card(Card::Clipboard);
    stage.app.hide_card(Card::Batteries);
    stage.save("hinzufuegen-vorher");
    // Auf dem freien Platz unten rechts stehen die Karten direkt im Menü.
    let gap = pos2(1800.0, 1050.0);
    right_click(&mut stage, gap);
    stage.save("hinzufuegen-luecke");
    assert!(egui::Popup::is_any_open(&stage.context));

    stage.click(pos2(1662.0, 1146.0));
    stage.frame(Vec::new());
    assert!(!stage.app.preferences.is_card_hidden("clipboard-card"));
    assert_eq!(stage.app.preferences.card_slots["clipboard-card"], 19, "genau auf dem angeklickten Platz");

    // Über einer Karte liegen sie im Untermenü.
    let at = stage.screen.targets[&Target::CpuCard].center();
    right_click(&mut stage, at);
    stage.click(at + vec2(40.0, 66.0));
    stage.frame(Vec::new());
    stage.save("hinzufuegen-untermenue");
    stage.click(at + vec2(240.0, 66.0));
    stage.frame(Vec::new());
    assert!(!stage.app.preferences.is_card_hidden("battery-devices-card"));
    assert_eq!(stage.app.preferences.card_slots["battery-devices-card"], 18);
    assert!(!egui::Popup::is_any_open(&stage.context));
}

#[test]
fn first_start_shows_a_wide_cpu_card() {
    let mut stage = Stage::first_start("erster-start", TABLET);
    stage.save("erster-start");
    assert!(stage.app.addable_cards().contains(&Card::System));
    assert_eq!(stage.app.preferences.card_sizes["cpu-card"], 2);
    // Wer schon Einstellungen hat, behält seine Ansicht.
    std::fs::write(stage.folder.join("einstellungen.json"), r#"{"onboardingComplete":true}"#).unwrap();
    let existing = Dashboard::new(&stage.folder, Backend::offline());
    assert!(existing.preferences.card_sizes.is_empty() && existing.preferences.hidden_cards.is_empty());
}

#[test]
fn right_click_changes_the_size() {
    let mut stage = Stage::new("groesse-menue", TABLET);
    let toggle = |stage: &mut Stage, name: &str| {
        stage.save(name);
        let at = stage.screen.targets[&Target::CpuCard].left_top() + vec2(60.0, 60.0);
        right_click(stage, at);
        stage.save(&format!("{name}-menue"));
        // Mit ausgeblendeten Karten steht "Karte hinzufügen" darüber.
        let entry = if stage.app.addable_cards().is_empty() { 108.0 } else { 150.0 };
        stage.click(at + vec2(40.0, entry));
        stage.frame(Vec::new());
        assert!(stage.app.view.arranging.is_none());
        stage.app.preferences.card_sizes["cpu-card"]
    };
    // Erst im automatischen Raster, dann auf festen Plätzen.
    assert_eq!(toggle(&mut stage, "groesse-auto"), 2);
    assert!(stage.app.preferences.card_slots.is_empty());
    assert_eq!(toggle(&mut stage, "groesse-auto-breit"), 1);
    stage.app.hide_card(Card::Clipboard);
    stage.frame(Vec::new());
    stage.app.start_arranging();
    stage.app.view.arranging.as_mut().unwrap().move_to(Card::Cpu, 4);
    stage.app.finish_arranging();
    assert_eq!(toggle(&mut stage, "groesse-fest"), 2);
    assert_eq!(stage.app.preferences.card_slots["cpu-card"], 3, "bleibt in ihrer Zeile");
    assert_eq!(toggle(&mut stage, "groesse-fest-breit"), 1);
}

#[test]
fn wide_cpu_card_lists_apps() {
    let mut stage = Stage::new("cpu-breit", TABLET);
    stage.app.preferences.card_sizes.insert("cpu-card".into(), 2);
    for font in [14, 22] {
        stage.app.preferences.font_size = Some(font);
        stage.save(&format!("cpu-breit-{font}"));
    }
    stage.app.preferences.font_size = None;
    stage.app.preferences.card_elements.insert("cpu-cores".into(), false);
    stage.save("cpu-breit-ohne-kerne");
    stage.app.preferences.card_elements.clear();
    stage.app.data.snapshot.top_load = None;
    stage.save("cpu-breit-wartet");
}

#[test]
fn right_click_lets_the_bars_glide() {
    let mut stage = Stage::new("balken", TABLET);
    let toggle = |stage: &mut Stage, name: &str| {
        let at = stage.screen.targets[&Target::CpuCard].left_top() + vec2(60.0, 60.0);
        right_click(stage, at);
        stage.save(name);
        stage.click(at + vec2(40.0, 150.0));
        stage.frame(Vec::new());
    };
    let bars = |stage: &mut Stage| {
        stage.frame(Vec::new());
        let card = stage.screen.targets[&Target::CpuCard];
        let rows = card.top() as usize..card.bottom() as usize;
        let columns = card.left() as usize..card.right() as usize;
        rows.flat_map(|y| stage.pixels[y * stage.size.0..][columns.clone()].to_vec()).collect::<Vec<_>>()
    };
    let new_reading = |stage: &mut Stage, load: f32| {
        // Erst zur Ruhe kommen lassen, dann das erste Bild mit einem späteren vergleichen.
        (0..8).for_each(|_| drop(bars(stage)));
        stage.app.data.snapshot.cpu.per_core.fill(load);
        let early = bars(stage);
        (0..6).for_each(|_| drop(bars(stage)));
        early != bars(stage)
    };
    stage.save("balken-vorher");
    assert!(new_reading(&mut stage, 90.0), "ohne Angabe gleiten die Balken");
    // Grafik und Arbeitsspeicher bewegen sich in denselben Bildern mit.
    let glides_alone = |stage: &mut Stage, change: fn(&mut Dashboard)| {
        (0..8).for_each(|_| stage.frame(Vec::new()));
        change(&mut stage.app);
        let below_header = stage.size.0 * 160;
        stage.frame(Vec::new());
        let early = stage.pixels[below_header..].to_vec();
        (0..8).for_each(|_| stage.frame(Vec::new()));
        early != stage.pixels[below_header..]
    };
    assert!(!glides_alone(&mut stage, |_| {}), "ohne neue Messung bewegt sich nichts");
    assert!(glides_alone(&mut stage, |app| app.data.snapshot.gpus[0].load = Some(5.0)));
    assert!(glides_alone(&mut stage, |app| app.data.snapshot.memory.available /= 4));
    stage.app.preferences.game_mode_override = Some(true);
    stage.frame(Vec::new());
    assert!(!new_reading(&mut stage, 20.0), "im Spielmodus nicht");
    stage.app.preferences.game_mode_override = None;
    toggle(&mut stage, "balken-menue-an");
    assert!(!stage.app.preferences.has_smooth_bars());
    assert!(!new_reading(&mut stage, 10.0), "abgeschaltet springen sie");
    toggle(&mut stage, "balken-menue");
    assert!(stage.app.preferences.has_smooth_bars());
}

#[test]
fn network_card_explains_its_app_list() {
    let mut stage = Stage::new("verkehr", TABLET);
    stage.save("verkehr-vorher");
    let at = stage.screen.targets[&Target::NetworkCard].center();
    right_click(&mut stage, at);
    stage.save("verkehr-menue");
    stage.click(at + vec2(40.0, 150.0));
    assert_eq!(stage.app.view.dialog, Some(Dialog::AppTraffic));
    for font in [14, 22] {
        stage.app.preferences.font_size = Some(font);
        for access in [TrafficAccess::Allowed, TrafficAccess::Missing, TrafficAccess::NeedsSignIn] {
            stage.app.view.traffic_access = access;
            let is_missing = access == TrafficAccess::Missing;
            stage.app.view.traffic_error = is_missing.then(|| "Abgebrochen. Es wurde nichts geändert.".into());
            stage.save(&format!("verkehr-{access:?}-{font}").to_lowercase());
        }
    }
}

#[test]
fn claude_card_in_every_state() {
    let mut stage = Stage::new("claude", TABLET);
    let others = Card::ALL.into_iter().filter(|card| !matches!(card, Card::Claude | Card::Cpu | Card::Network));
    stage.app.preferences.hidden_cards = others.map(|card| card.key().to_string()).collect();
    for font in [14, 22] {
        stage.app.preferences.font_size = Some(font);
        stage.save(&format!("claude-{font}"));
    }
    stage.app.data.claude.error = Some(ClaudeError::Failed);
    stage.save("claude-alt");
    stage.app.data.claude.limits.clear();
    stage.app.data.claude.read_at = None;
    for english in [false, true] {
        stage.app.text.english = english;
        for error in [ClaudeError::NotInstalled, ClaudeError::NoLimits, ClaudeError::Unsupported, ClaudeError::Failed] {
            stage.app.data.claude.error = Some(error);
            stage.save(&format!("claude-{error:?}-{english}").to_lowercase());
        }
    }
}

#[test]
fn right_click_elsewhere_closes_the_card_menu() {
    let mut stage = Stage::new("rechtsklick-zu", TABLET);
    stage.save("rechtsklick-zu");
    let at = stage.screen.targets[&Target::CpuCard].center();
    stage.frame(vec![Input::PointerMoved(at)]);
    stage.frame(vec![pointer_button(at, PointerButton::Secondary, true)]);
    stage.frame(vec![pointer_button(at, PointerButton::Secondary, false)]);
    assert!(egui::Popup::is_any_open(&stage.context));
    stage.click(pos2(5.0, 5.0));
    assert!(!egui::Popup::is_any_open(&stage.context));
    assert!(stage.app.preferences.hidden_cards.is_empty());

    // Über einem offenen Fenster gehört der Klick nicht der Kachel dahinter.
    stage.app.open(Dialog::Menu);
    stage.frame(Vec::new());
    stage.frame(vec![Input::PointerMoved(at)]);
    stage.frame(vec![pointer_button(at, PointerButton::Secondary, true)]);
    stage.frame(vec![pointer_button(at, PointerButton::Secondary, false)]);
    assert!(!egui::Popup::is_any_open(&stage.context));
}

#[test]
fn long_touch_opens_the_card_menu() {
    let mut stage = Stage::new("langer-druck", TABLET);
    stage.save("langer-druck");
    let at = stage.screen.targets[&Target::CpuCard].center();
    let touch =
        |phase| Input::Touch { device_id: egui::TouchDeviceId(1), id: egui::TouchId(1), phase, pos: at, force: None };
    stage.frame(vec![
        touch(egui::TouchPhase::Start),
        Input::PointerMoved(at),
        pointer_button(at, PointerButton::Primary, true),
    ]);
    stage.frame(Vec::new());
    assert!(!egui::Popup::is_any_open(&stage.context), "kurzer Tipp öffnet nichts");
    for _ in 0..10 {
        stage.frame(Vec::new());
    }
    assert!(egui::Popup::is_any_open(&stage.context));
    stage.frame(vec![
        touch(egui::TouchPhase::End),
        pointer_button(at, PointerButton::Primary, false),
        Input::PointerGone,
    ]);
    stage.frame(Vec::new());
    assert!(egui::Popup::is_any_open(&stage.context), "Loslassen darf das Menü nicht schließen");
    stage.click(at + vec2(40.0, 24.0));
    assert!(stage.app.preferences.is_card_hidden(Card::Cpu.key()));
}

/// Ein Finger erscheint aus dem Nichts, tippt und ist wieder weg. Der Tipp muss
/// zählen, egal wie sich die Ereignisse auf die gezeichneten Bilder verteilen.
#[test]
fn every_kind_of_tap_counts() {
    let button = |pos, pressed| Input::PointerButton {
        pos,
        button: PointerButton::Primary,
        pressed,
        modifiers: Modifiers::NONE,
    };
    type Tap = fn(Pos2, &dyn Fn(Pos2, bool) -> Input) -> Vec<Vec<Input>>;
    let taps: [(&str, Tap); 4] = [
        ("alles in einem Bild", |at, button| {
            vec![vec![Input::PointerMoved(at), button(at, true), button(at, false), Input::PointerGone]]
        }),
        ("Druck und Loslassen getrennt", |at, button| {
            vec![vec![Input::PointerMoved(at), button(at, true)], vec![button(at, false), Input::PointerGone]]
        }),
        ("erst bewegt", |at, button| {
            vec![vec![Input::PointerMoved(at)], vec![button(at, true), button(at, false), Input::PointerGone]]
        }),
        ("gehalten", |at, button| {
            vec![
                vec![Input::PointerMoved(at), button(at, true)],
                vec![],
                vec![],
                vec![button(at, false)],
                vec![Input::PointerGone],
            ]
        }),
    ];
    for (name, tap) in taps {
        let mut stage = Stage::new("tippen", TABLET);
        stage.save("tippen");
        stage.frame(vec![Input::PointerGone]);
        stage.time += 60.0;
        let menu = stage.screen.targets[&Target::MenuButton].center();
        for events in tap(menu, &button) {
            stage.frame(events);
        }
        stage.frame(Vec::new());
        assert_eq!(stage.app.view.dialog, Some(Dialog::Menu), "Tipp verloren: {name}");
    }
}

/// Zeichnet die Bilder für die README neu, nur mit Beispielwerten.
#[test]
#[ignore]
fn readme_pictures() {
    let mut stage = Stage::first_start("readme", (1600, 1000));
    let app = &mut stage.app;
    app.preferences.language = Some("en".into());
    app.preferences.font_size = Some(16);
    app.settings_changed();
    app.data.snapshot.disks.iter_mut().filter(|disk| disk.mount == "E:").for_each(|disk| disk.free *= 8);
    app.data.snapshot.system.host_name = "MY-PC".into();
    app.data.snapshot.batteries = [("Mouse", 64, false), ("Headset", 80, false)]
        .map(|(name, percent, charging)| DeviceBattery { name: name.into(), percent, charging })
        .into();
    app.data.media.discord.window_title = "#general | Friends - Discord".into();
    if let Some(audio) = &mut app.data.audio {
        audio.input_devices[0].name = "Microphone (USB Audio Device)".into();
    }
    app.data.claude.limits.truncate(2);
    app.data.claude.requested_for_test();
    app.data.clipboard = ["https://example.org", "cargo build --release", "Milk, bread, butter"].map(Into::into).into();
    let programs = [("Explorer", "explorer.exe"), ("Notepad", "notepad.exe"), ("Registry", "regedit.exe")];
    let items: Vec<_> = programs
        .map(|(name, file)| {
            let path = PathBuf::from(r"C:\Windows").join(file);
            let target = path.to_string_lossy().into_owned();
            apps::LaunchItem {
                id: name.into(),
                name: name.into(),
                path,
                target,
                icon_location: String::new(),
                is_app: true,
            }
        })
        .into();
    app.preferences.quick_app_favorites = items.iter().map(|item| item.id.clone()).collect();
    app.handle(Event::StartMenu { launchers: Vec::new(), games: Vec::new(), items });
    load_images(&mut stage);
    let folder = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    std::fs::create_dir_all(folder.join("docs")).unwrap();
    let picture = |stage: &mut Stage, name: &str| {
        stage.save(name);
        std::fs::copy(folder.join(format!("target/ansichten/{name}.png")), folder.join(format!("docs/{name}.png")))
            .unwrap();
    };
    stage.app.preferences.theme = Some("graphite".into());
    picture(&mut stage, "dark");
    stage.app.preferences.theme = None;
    stage.app.preferences.appearance_mode = Some("light".into());
    stage.app.preferences.design_system = Some("glass".into());
    picture(&mut stage, "light");
}
