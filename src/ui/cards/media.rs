//! Kacheln für Spiel, Spotify, Discord und Ton.

use egui::epaint::{PathShape, PathStroke};
use egui::{Align, Align2, Color32, CursorIcon, Layout, Rect, Response, Sense, Stroke, StrokeKind, Ui, pos2, vec2};

use crate::app::Dialog;
use crate::app::backend::{Command, ImageSource, MediaCommand};
use crate::platform::audio::{Device, Direction};
use crate::platform::shell;
use crate::ui::theme::{Theme, mix};
use crate::ui::widgets::{
    IconShape, card_heading, cover_image, empty_state, fitted_text, icon, icon_button, inside, muted, one_line, select,
    slider, spaced_text, split_row, status, text,
};
use crate::ui::{DISCORD_LOGO, Scene};

const SPOTIFY_GREEN: Color32 = Color32::from_rgb(0x1E, 0xD7, 0x60);

// --- Spiel und Launcher ---

pub fn game(ui: &mut Ui, scene: &mut Scene) {
    let shows = |element: &str| scene.app.preferences.is_element_visible(element);
    let (shows_game, shows_library, shows_launchers) =
        (shows("active-game"), shows("game-library"), shows("launchers"));
    let area = ui.available_rect_before_wrap();
    if !shows_launchers {
        game_pane(ui, scene, shows_game, shows_library);
        return;
    }
    if !shows_game && !shows_library {
        launcher_pane(ui, scene);
        return;
    }
    let (left, right) = area.split_left_right_at_fraction(0.5);
    inside(ui, left.with_max_x(left.right() - 14.0), Layout::top_down(Align::Min), |ui| {
        game_pane(ui, scene, shows_game, shows_library);
    });
    ui.painter().vline(area.center().x, area.y_range(), Stroke::new(1.0_f32, scene.theme.border));
    inside(ui, right.with_min_x(right.left() + 14.0), Layout::top_down(Align::Min), |ui| launcher_pane(ui, scene));
}

fn game_pane(ui: &mut Ui, scene: &mut Scene, shows_game: bool, shows_library: bool) {
    let (theme, language) = (scene.theme, scene.text);
    let bottom = ui.available_rect_before_wrap().bottom() - 2.0;
    if shows_game {
        let game = scene.app.data.game.clone();
        let launching = scene.app.data.launching.as_ref().map(|(name, _)| name.clone());
        let state = match (&game, &launching) {
            (Some(_), _) => "Aktiv",
            (None, Some(_)) => "Startet",
            (None, None) => "Wartet",
        };
        card_heading(ui, theme, language.t("Aktives Spiel"), |ui| status(ui, theme, language.t(state)));
        let has_volume = game.is_some();
        ui.add_space(if has_volume || ui.available_height() < 130.0 { 2.0 } else { 18.0 });
        let picture = game.as_ref().and_then(|game| {
            let path = game.path.clone();
            scene.image(&format!("programm:{}", path.display()), || ImageSource::Program(vec![path]))
        });
        ui.horizontal(|ui| {
            let (area, _) = ui.allocate_exact_size(vec2(46.0, 46.0), Sense::hover());
            ui.painter().rect(area, 10, theme.tile, theme.border_stroke(), StrokeKind::Inside);
            let title = game.as_ref().map(|game| game.name.as_str()).or(launching.as_deref());
            match picture {
                Some(picture) => cover_image(ui, &picture, area.shrink(6.0), 4),
                None => {
                    let letter = title.and_then(|name| name.chars().next()).unwrap_or('G').to_uppercase().to_string();
                    let color = if theme.light || theme.glass { theme.text } else { Color32::WHITE };
                    ui.painter().text(area.center(), Align2::CENTER_CENTER, letter, theme.bold(18.0), color);
                }
            }
            ui.vertical(|ui| {
                ui.spacing_mut().item_spacing.y = 2.0;
                ui.add_space(4.0);
                one_line(ui, theme.bold(14.0), theme.text, title.unwrap_or(language.t("Kein Spiel aktiv")));
                let detail = match (&game, &launching) {
                    (Some(game), _) => game.process_name.as_str(),
                    (None, Some(_)) => language.t("Wird gestartet"),
                    (None, None) => language.t("Spielerkennung bereit"),
                };
                one_line(ui, theme.regular(11.5), theme.muted, detail);
            });
        });
        if let Some(game) = &game {
            game_volume(ui, scene, &game.process_name);
        }
    }
    if shows_library {
        let height = 34.0;
        ui.add_space((bottom - ui.cursor().top() - height).max(4.0));
        if row_button(ui, theme, icon::APPS, language.t("Spielebibliothek"), height).clicked() {
            scene.app.open(Dialog::Library);
        }
    }
}

fn game_volume(ui: &mut Ui, scene: &mut Scene, process: &str) {
    let (theme, language) = (scene.theme, scene.text);
    let volume = scene.app.data.game_volume;
    let label = volume.map_or("--%".into(), |volume| format!("{volume}%"));
    split_row(
        ui,
        18.0,
        |ui| drop(text(ui, theme, 11.5, language.t("Spiel-Lautstärke"))),
        |ui| drop(text(ui, theme, 11.5, &label)),
    );
    let mut value = f32::from(volume.unwrap_or(100));
    if slider(ui, theme, &mut value, 0.0..=100.0, volume.is_some()).changed() {
        scene.app.data.game_volume = Some(value as u8);
        scene.app.backend.command(Command::SetAppVolume(process.to_string(), value as u8));
    }
    let hint = if volume.is_some() { "Lautstärke des Spiels" } else { "Noch kein Spielton erkannt" };
    muted(ui, theme, 10.5, language.t(hint));
}

/// Breite Schaltfläche "Symbol Text →".
pub fn row_button(ui: &mut Ui, theme: &Theme, symbol: &str, label: &str, height: f32) -> Response {
    let (area, response) = ui.allocate_exact_size(vec2(ui.available_width(), height), Sense::click());
    let fill = if response.hovered() { mix(theme.accent, theme.card_end, 0.22) } else { Color32::TRANSPARENT };
    ui.painter().rect(area, 10, fill, theme.border_stroke(), StrokeKind::Inside);
    let y = area.center().y;
    let accent = if theme.light { theme.accent } else { theme.glow };
    ui.painter().text(pos2(area.left() + 14.0, y), Align2::LEFT_CENTER, symbol, theme.icon(14.0), accent);
    ui.painter().text(pos2(area.left() + 38.0, y), Align2::LEFT_CENTER, label, theme.regular(12.0), theme.text);
    ui.painter().text(pos2(area.right() - 14.0, y), Align2::RIGHT_CENTER, "→", theme.regular(14.0), accent);
    response.on_hover_cursor(CursorIcon::PointingHand)
}

fn launcher_pane(ui: &mut Ui, scene: &mut Scene) {
    let (theme, language) = (scene.theme, scene.text);
    let mut rescan = false;
    card_heading(ui, theme, language.t("Launcher"), |ui| {
        let hint = language.t("Launcher neu suchen");
        rescan = icon_button(ui, theme, icon::REFRESH, 24.0, IconShape::Plain, hint).clicked();
    });
    if rescan {
        scene.app.rescan_start_menu();
    }
    let launchers = scene.app.data.start_menu.as_ref().map(|menu| menu.launchers.clone());
    let Some(launchers) = launchers else {
        empty_state(ui, theme, language.t("Launcher werden gesucht …"));
        return;
    };
    if launchers.is_empty() {
        empty_state(ui, theme, language.t("Keine Launcher-Verknüpfungen im Windows-Startmenü gefunden."));
        return;
    }
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing = vec2(6.0, 6.0);
        for launcher in &launchers {
            let picture = app_image(scene, &launcher.item);
            let galley = ui.painter().layout_no_wrap(launcher.name.into(), theme.bold(11.5), theme.text);
            let (area, response) = ui.allocate_exact_size(vec2(galley.size().x + 48.0, 30.0), Sense::click());
            let fill = if response.hovered() { mix(theme.accent, theme.card_end, 0.3) } else { theme.field };
            ui.painter().rect(area, 15, fill, theme.border_stroke(), StrokeKind::Inside);
            let image_area = Rect::from_center_size(pos2(area.left() + 18.0, area.center().y), vec2(20.0, 20.0));
            if let Some(picture) = picture {
                cover_image(ui, &picture, image_area, 4);
            }
            let position = pos2(area.left() + 34.0, area.center().y - galley.size().y / 2.0);
            ui.painter().galley(position, galley, theme.text);
            if response.on_hover_cursor(CursorIcon::PointingHand).clicked() {
                let _ = shell::open(&launcher.item.path.to_string_lossy());
            }
        }
    });
}

/// Symbol eines Startmenü-Eintrags.
pub fn app_image(scene: &mut Scene, item: &crate::services::apps::LaunchItem) -> Option<egui::TextureHandle> {
    // Das Ziel statt der Verknüpfung vermeidet den kleinen Pfeil im Symbol.
    scene.image(&format!("app:{}", item.id), || {
        let location = item.icon_location.to_lowercase();
        let mut paths = Vec::new();
        if location.ends_with(".ico") || location.ends_with(".exe") {
            // Manche Verknüpfungen enthalten doppelte Trennzeichen.
            paths.push(std::path::Path::new(&item.icon_location).components().collect());
        }
        if item.is_app {
            paths.push(item.target.clone().into());
        }
        paths.push(item.path.clone());
        ImageSource::Program(paths)
    })
}

// --- Spotify ---

pub fn spotify(ui: &mut Ui, scene: &mut Scene) {
    let (theme, language) = (scene.theme, scene.text);
    let running = scene.app.data.media.spotify.running;
    let state = if running { "Läuft" } else { "Geschlossen" };
    card_heading(ui, theme, "Spotify", |ui| status(ui, theme, language.t(state)));
    let track = scene.app.current_track();
    if scene.app.preferences.is_element_visible("spotify-track") {
        let lookup = scene.app.preferences.spotify_artwork_lookup == Some(true);
        let cover = track.as_ref().filter(|_| lookup).and_then(|track| {
            let key = format!("cover:{}|{}", track.artist, track.title);
            scene.image(&key, || ImageSource::Artwork { title: track.title.clone(), artist: track.artist.clone() })
        });
        ui.horizontal(|ui| {
            let (area, _) = ui.allocate_exact_size(vec2(50.0, 50.0), Sense::hover());
            match cover {
                Some(cover) => cover_image(ui, &cover, area, 8),
                None => {
                    ui.painter().rect(area, 10, theme.tile, theme.border_stroke(), StrokeKind::Inside);
                    spotify_logo(ui, area.center(), 13.0);
                }
            }
            ui.vertical(|ui| {
                ui.spacing_mut().item_spacing.y = 2.0;
                ui.add_space(6.0);
                let (title, detail) = match &track {
                    Some(track) => (track.title.as_str(), track.artist.as_str()),
                    None if running => (language.t("Spotify geöffnet"), language.t("Keine Wiedergabe")),
                    None => (language.t("Spotify geschlossen"), language.t("Öffne Spotify für die Mediensteuerung")),
                };
                one_line(ui, theme.bold(14.0), theme.text, title);
                one_line(ui, theme.regular(11.5), theme.muted, detail);
            });
        });
    }
    if scene.app.preferences.is_element_visible("spotify-controls") {
        spotify_controls(ui, scene, track.is_some());
    }
}

fn spotify_logo(ui: &Ui, center: egui::Pos2, radius: f32) {
    ui.painter().circle_filled(center, radius, SPOTIFY_GREEN);
    for (offset, width, thickness) in [(-0.34, 0.62, 0.16), (0.0, 0.52, 0.14), (0.32, 0.42, 0.12)] {
        let points = (0..=8)
            .map(|step| {
                let x = step as f32 / 4.0 - 1.0;
                center + vec2(x * width * radius, (offset + 0.12 * x * x + 0.05 * x) * radius)
            })
            .collect();
        let stroke = PathStroke::new(thickness * radius, Color32::from_rgb(0x10, 0x21, 0x16));
        ui.painter().add(PathShape::line(points, stroke));
    }
}

fn spotify_controls(ui: &mut Ui, scene: &mut Scene, playing: bool) {
    let (theme, language) = (scene.theme, scene.text);
    let mut command = None;
    ui.horizontal(|ui| {
        ui.set_height(42.0);
        ui.spacing_mut().item_spacing.x = 8.0;
        if icon_button(ui, theme, icon::OPEN, 32.0, IconShape::Plain, language.t("Spotify öffnen")).clicked() {
            let _ = shell::open("spotify:");
        }
        if icon_button(ui, theme, icon::PREVIOUS, 32.0, IconShape::Plain, language.t("Vorheriger Titel")).clicked() {
            command = Some(MediaCommand::Previous);
        }
        let (area, response) = ui.allocate_exact_size(vec2(42.0, 42.0), Sense::click());
        let green = if response.hovered() { mix(Color32::WHITE, SPOTIFY_GREEN, 0.2) } else { SPOTIFY_GREEN };
        ui.painter().circle_filled(area.center(), 21.0, green);
        let symbol = if playing { icon::PAUSE } else { icon::PLAY };
        ui.painter().text(area.center(), Align2::CENTER_CENTER, symbol, theme.icon(17.0), Color32::from_rgb(8, 24, 14));
        let hint = language.t("Wiedergeben / Pause");
        if response.on_hover_cursor(CursorIcon::PointingHand).on_hover_text(hint).clicked() {
            command = Some(MediaCommand::PlayPause);
        }
        if icon_button(ui, theme, icon::NEXT, 32.0, IconShape::Plain, language.t("Nächster Titel")).clicked() {
            command = Some(MediaCommand::Next);
        }
        let hint = scene.app.spotify_hint();
        let can_add = scene.app.can_add_track();
        ui.add_enabled_ui(can_add, |ui| {
            let shape = IconShape::Circle;
            if icon_button(
                ui,
                theme,
                icon::ADD,
                32.0,
                shape,
                language.t("Aktuellen Titel zur ausgewählten Playlist hinzufügen"),
            )
            .clicked()
            {
                scene.app.add_current_track();
            }
        })
        .response
        .on_disabled_hover_text(hint);
    });
    if let Some(command) = command {
        scene.app.backend.command(Command::Media(command));
    }

    let volume = scene.app.data.spotify_volume;
    let label = volume.map_or("--%".into(), |volume| format!("{volume}%"));
    split_row(
        ui,
        18.0,
        |ui| drop(text(ui, theme, 11.5, language.t("Spotify-Lautstärke"))),
        |ui| drop(text(ui, theme, 11.5, &label)),
    );
    let mut value = f32::from(volume.unwrap_or(0));
    if slider(ui, theme, &mut value, 0.0..=100.0, volume.is_some()).changed() {
        scene.app.data.spotify_volume = Some(value as u8);
        scene.app.backend.command(Command::SetAppVolume("Spotify.exe".into(), value as u8));
    }
    if scene.app.spotify.card_message.is_some() || scene.app.spotify.status.connected {
        muted(ui, theme, 10.5, &scene.app.spotify_hint());
    }
}

// --- Discord ---

pub fn discord(ui: &mut Ui, scene: &mut Scene) {
    let (theme, language) = (scene.theme, scene.text);
    let discord = scene.app.data.media.discord.clone();
    if scene.app.preferences.is_element_visible("discord-profile") {
        let logo = scene.asset(ui, "discord", DISCORD_LOGO);
        ui.horizontal(|ui| {
            let (area, _) = ui.allocate_exact_size(vec2(42.0, 42.0), Sense::hover());
            ui.painter().circle_filled(area.center(), 21.0, Color32::from_rgb(0x58, 0x65, 0xF2));
            cover_image(ui, &logo, area.shrink(10.0), 0);
            ui.vertical(|ui| {
                ui.spacing_mut().item_spacing.y = 1.0;
                ui.add_space(3.0);
                one_line(ui, theme.bold(14.0), theme.text, discord_name(&discord.window_title));
                status(ui, theme, language.t(if discord.running { "Offen" } else { "Geschlossen" }));
            });
        });
    }
    if !scene.app.preferences.is_element_visible("discord-actions") {
        return;
    }
    ui.add_space(8.0);
    const GAP: f32 = 6.0;
    let width = (ui.available_width() - 4.0 * GAP) / 5.0;
    let unavailable = language.t("Discord bietet dafür kein verlässliches Standard-Tastenkürzel");
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = GAP;
        let size = vec2(width, (theme.line(10.0) + 38.0).max(54.0));
        let running = discord.running;
        if tile(ui, theme, icon::MICROPHONE, language.t("Stumm"), size, running)
            .on_hover_text(language.t("Mikrofon stumm schalten"))
            .clicked()
        {
            scene.app.backend.command(Command::Discord(b'M'));
        }
        if tile(ui, theme, icon::HEADPHONES, language.t("Deafen"), size, running)
            .on_hover_text(language.t("Hören stumm schalten"))
            .clicked()
        {
            scene.app.backend.command(Command::Discord(b'D'));
        }
        tile(ui, theme, icon::CAMERA, language.t("Kamera"), size, false).on_hover_text(unavailable);
        tile(ui, theme, icon::SCREEN, language.t("Stream"), size, false).on_hover_text(unavailable);
        if tile(ui, theme, icon::OPEN, language.t("Öffnen"), size, true).clicked() {
            let _ = shell::open("discord://-/");
        }
    });
}

/// Fenstertitel ohne den angehängten Programmnamen.
fn discord_name(window_title: &str) -> &str {
    let name = window_title.split(" - Discord").next().unwrap_or_default().trim();
    if name.is_empty() { "Discord" } else { name }
}

/// Kachel mit Symbol über der Beschriftung.
fn tile(ui: &mut Ui, theme: &Theme, symbol: &str, label: &str, size: egui::Vec2, enabled: bool) -> Response {
    let sense = if enabled { Sense::click() } else { Sense::hover() };
    let (area, response) = ui.allocate_exact_size(size, sense);
    let strength = if enabled { 1.0 } else { 0.4 };
    let hovered = enabled && response.hovered();
    let fill = if hovered { mix(theme.accent, theme.tile, 0.35) } else { theme.tile };
    ui.painter().rect(area, 9, fill.gamma_multiply(strength), theme.border_stroke(), StrokeKind::Inside);
    let color = if theme.light || theme.glass { theme.text } else { Color32::from_gray(0xEE) }.gamma_multiply(strength);
    let icon_position = pos2(area.center().x, area.top() + size.y * 0.37);
    ui.painter().text(icon_position, Align2::CENTER_CENTER, symbol, theme.icon(16.0), color);
    let label_position = pos2(area.center().x, area.top() + size.y * 0.76);
    fitted_text(ui, label_position, label, theme.regular(10.0), color, size.x - 8.0);
    if enabled { response.on_hover_cursor(CursorIcon::PointingHand) } else { response }
}

// --- Ton ---

pub fn audio(ui: &mut Ui, scene: &mut Scene) {
    let shows = |element: &str| scene.app.preferences.is_element_visible(element);
    let (output, input, devices) = (shows("audio-output"), shows("audio-input"), shows("audio-devices"));
    let area = ui.available_rect_before_wrap();
    let (left, right) = if devices { area.split_left_right_at_fraction(0.5) } else { (area, Rect::NOTHING) };
    let left = if devices { left.with_max_x(left.right() - 14.0) } else { left };
    inside(ui, left, Layout::top_down(Align::Min), |ui| {
        card_heading(ui, scene.theme, "Audio", |_| {});
        let count = usize::from(output) + usize::from(input);
        let space = ((ui.available_height() - count as f32 * 54.0) / (count + 1).max(1) as f32).clamp(2.0, 26.0);
        for (visible, direction) in [(output, Direction::Output), (input, Direction::Input)] {
            if visible {
                ui.add_space(space);
                channel(ui, scene, direction);
            }
        }
    });
    if !devices {
        return;
    }
    ui.painter().vline(area.center().x, area.y_range(), Stroke::new(1.0_f32, scene.theme.border));
    inside(ui, right.with_min_x(right.left() + 14.0), Layout::top_down(Align::Min), |ui| {
        card_heading(ui, scene.theme, scene.text.t("Geräteauswahl"), |_| {});
        ui.add_space(4.0);
        device_select(ui, scene, Direction::Output);
        device_select(ui, scene, Direction::Input);
    });
}

fn small_caps(ui: &mut Ui, theme: &Theme, label: &str) {
    ui.label(spaced_text(&label.to_uppercase(), theme.regular(10.5), theme.text, 0.8));
}

fn channel(ui: &mut Ui, scene: &mut Scene, direction: Direction) {
    let (theme, language) = (scene.theme, scene.text);
    let is_output = direction == Direction::Output;
    let endpoint = scene.app.data.audio.as_mut().and_then(|state| match direction {
        Direction::Output => state.output.as_mut(),
        Direction::Input => state.input.as_mut(),
    });
    small_caps(ui, theme, language.t(if is_output { "Ausgabe" } else { "Mikrofon-Lautstärke" }));
    let mut commands = Vec::new();
    ui.horizontal(|ui| {
        let width = ui.available_width();
        let muted = endpoint.as_ref().is_some_and(|endpoint| endpoint.muted);
        let volume = endpoint.as_ref().map(|endpoint| endpoint.volume);
        let mut value = f32::from(volume.unwrap_or(0));
        let changed = ui
            .allocate_ui(vec2((width - 54.0 - theme.scaled(38.0)).max(40.0), 32.0), |ui| {
                ui.with_layout(Layout::left_to_right(Align::Center), |ui| {
                    slider(ui, theme, &mut value, 0.0..=100.0, volume.is_some()).changed()
                })
                .inner
            })
            .inner;
        ui.allocate_ui_with_layout(vec2(theme.scaled(38.0), 32.0), Layout::right_to_left(Align::Center), |ui| {
            text(ui, theme, 12.0, &volume.map_or("--%".into(), |_| format!("{value:.0}%")));
        });
        let (symbol, hint) = match (is_output, muted) {
            (true, false) => (icon::SPEAKER, "Ausgabe stummschalten"),
            (true, true) => (icon::MUTED, "Ausgabe aktivieren"),
            (false, false) => (icon::MICROPHONE, "Mikrofon stummschalten"),
            (false, true) => (icon::MICROPHONE_OFF, "Mikrofon aktivieren"),
        };
        let toggled = ui
            .add_enabled_ui(volume.is_some(), |ui| {
                icon_button(ui, theme, symbol, 32.0, IconShape::Square, language.t(hint)).clicked()
            })
            .inner;
        if let Some(endpoint) = endpoint {
            // Sofort anzeigen; die Bestätigung von Windows folgt.
            if changed {
                endpoint.volume = value as u8;
                commands.push(Command::SetVolume(direction, endpoint.volume));
            }
            if toggled {
                endpoint.muted = !endpoint.muted;
                commands.push(Command::SetMuted(direction, endpoint.muted));
            }
        }
    });
    for command in commands {
        scene.app.backend.command(command);
    }
}

fn device_select(ui: &mut Ui, scene: &mut Scene, direction: Direction) {
    let (theme, language) = (scene.theme, scene.text);
    let is_output = direction == Direction::Output;
    small_caps(ui, theme, language.t(if is_output { "Ausgabegerät" } else { "Mikrofon" }));
    let none = Vec::new();
    let (devices, current): (&Vec<Device>, Option<&str>) = match &scene.app.data.audio {
        Some(state) if is_output => (&state.output_devices, state.output.as_ref().map(|e| e.id.as_str())),
        Some(state) => (&state.input_devices, state.input.as_ref().map(|e| e.id.as_str())),
        None => (&none, None),
    };
    let placeholder = match (scene.app.data.audio.is_some(), is_output) {
        (false, _) => "Wird erkannt …",
        (true, true) => "Kein Ausgabegerät gefunden",
        (true, false) => "Kein Mikrofon gefunden",
    };
    let names: Vec<String> = devices.iter().map(|device| device.name.clone()).collect();
    let selected = devices.iter().position(|device| Some(device.id.as_str()) == current);
    let id = if is_output { "ausgabegeraet" } else { "mikrofon" };
    if let Some(index) = select(ui, theme, id, selected, language.t(placeholder), &names) {
        scene.app.backend.command(Command::SetDefaultDevice(devices[index].id.clone()));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn strips_the_program_name() {
        assert_eq!(discord_name("#allgemein | Server - Discord"), "#allgemein | Server");
        assert_eq!(discord_name("Discord"), "Discord");
        assert_eq!(discord_name(""), "Discord");
    }
}
