//! Spotify-Konto in den Einstellungen und auf der Kachel.

use super::Dashboard;
use super::backend::Event;
use crate::platform::shell;
use crate::services::spotify::{Playlist, Spotify, Status};

pub struct SpotifyState {
    service: Spotify,
    pub status: Status,
    pub playlists: Vec<Playlist>,
    pub client_id_input: String,
    /// Läuft gerade eine Anmeldung oder Abfrage?
    pub busy: bool,
    /// Meldung in den Einstellungen.
    pub settings_message: Option<Result<String, String>>,
    /// Meldung auf der Kachel.
    pub card_message: Option<String>,
}

impl SpotifyState {
    pub fn new(data_directory: &std::path::Path) -> Self {
        Self {
            service: Spotify::new(data_directory),
            status: Status::default(),
            playlists: Vec::new(),
            client_id_input: String::new(),
            busy: false,
            settings_message: None,
            card_message: None,
        }
    }
}

impl Dashboard {
    pub fn load_spotify_status(&mut self) {
        let service = self.spotify.service.clone();
        self.backend.run(move |emitter| emitter.emit(Event::SpotifyStatus(service.status())));
    }

    pub fn connect_spotify(&mut self) {
        let client_id = self.spotify.client_id_input.trim().to_string();
        self.preferences.spotify_client_id = Some(client_id.clone());
        self.settings_changed();
        self.spotify.busy = true;
        self.spotify.settings_message = Some(Ok(self.text.t("Spotify öffnet sich zur sicheren Anmeldung …").into()));
        let service = self.spotify.service.clone();
        self.backend.run(move |emitter| {
            let result = service.connect(&client_id, shell::open_web).and_then(|()| service.status());
            emitter.emit(Event::SpotifyStatus(result));
        });
    }

    pub fn disconnect_spotify(&mut self) {
        let service = self.spotify.service.clone();
        self.spotify.playlists.clear();
        self.preferences.spotify_playlist_id = None;
        self.settings_changed();
        self.backend.run(move |emitter| {
            emitter.emit(Event::SpotifyStatus(service.disconnect().and_then(|()| service.status())));
        });
    }

    pub fn add_current_track(&mut self) {
        let Some(playlist) = self.preferences.spotify_playlist_id.clone() else {
            return;
        };
        self.spotify.busy = true;
        self.spotify.card_message = Some(self.text.t("Aktueller Titel wird zu Spotify hinzugefügt …").into());
        let service = self.spotify.service.clone();
        self.backend.run(move |emitter| emitter.emit(Event::SpotifyAdded(service.add_current_track(&playlist))));
    }

    pub(super) fn on_spotify_status(&mut self, result: Result<Status, String>) {
        self.spotify.busy = false;
        match result {
            Ok(status) => {
                if self.spotify.client_id_input.is_empty() {
                    self.spotify.client_id_input = if status.client_id.is_empty() {
                        self.preferences.spotify_client_id.clone().unwrap_or_default()
                    } else {
                        status.client_id.clone()
                    };
                }
                self.spotify.settings_message = None;
                if status.connected {
                    let service = self.spotify.service.clone();
                    self.backend.run(move |emitter| emitter.emit(Event::SpotifyPlaylists(service.playlists())));
                }
                self.spotify.status = status;
            }
            Err(message) => self.spotify.settings_message = Some(Err(self.text.error(&message))),
        }
    }

    pub(super) fn on_spotify_playlists(&mut self, result: Result<Vec<Playlist>, String>) {
        match result {
            Ok(playlists) => {
                // Eine gelöschte Playlist darf nicht gewählt bleiben.
                let chosen = self.preferences.spotify_playlist_id.as_deref();
                if chosen.is_some_and(|id| !playlists.iter().any(|playlist| playlist.id == id)) {
                    self.preferences.spotify_playlist_id = None;
                    self.settings_changed();
                }
                self.spotify.playlists = playlists;
            }
            Err(message) => self.spotify.settings_message = Some(Err(self.text.error(&message))),
        }
    }

    pub(super) fn on_spotify_added(&mut self, result: Result<String, String>) {
        self.spotify.busy = false;
        self.spotify.card_message = Some(match result {
            Ok(title) => self.text.f("„{}“ wurde zur Playlist hinzugefügt.", &[&title]),
            Err(message) => self.text.error(&message),
        });
    }

    /// Hinweis unter der Lautstärke auf der Spotify-Kachel.
    pub fn spotify_hint(&self) -> String {
        if let Some(message) = &self.spotify.card_message {
            return message.clone();
        }
        let hint = if !self.spotify.status.connected {
            self.text.t("Spotify in den Einstellungen verbinden.")
        } else if self.preferences.spotify_playlist_id.is_none() {
            self.text.t("Wähle in den Einstellungen eine Ziel-Playlist aus.")
        } else {
            self.text.t("Bereit: Fügt den aktuellen Spotify-Titel hinzu.")
        };
        hint.into()
    }

    pub fn can_add_track(&self) -> bool {
        self.spotify.status.connected && !self.spotify.busy && self.preferences.spotify_playlist_id.is_some()
    }
}
