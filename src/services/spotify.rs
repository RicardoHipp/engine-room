//! Spotify-Konto: Anmeldung mit PKCE, Playlists und "aktuellen Titel hinzufügen".

use std::io::{Read, Write};
use std::net::TcpListener;
use std::path::Path;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use base64::Engine;
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};

use super::http::{Body, Client};
use super::secrets::SecretFile;

/// Diese Adresse muss im Spotify Developer Dashboard eingetragen sein.
pub const REDIRECT_URI: &str = "http://127.0.0.1:43821/callback";
const CALLBACK_ADDRESS: &str = "127.0.0.1:43821";
const LOGIN_TIMEOUT: Duration = Duration::from_secs(180);
const SCOPES: [&str; 6] = [
    "user-read-currently-playing",
    "user-read-private",
    "playlist-read-private",
    "playlist-read-collaborative",
    "playlist-modify-public",
    "playlist-modify-private",
];

#[derive(Clone, Default, Serialize, Deserialize)]
#[serde(default)]
struct Login {
    client_id: String,
    access_token: String,
    refresh_token: String,
    /// Sekunden seit 1970.
    expires_at: u64,
    scopes: Vec<String>,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Status {
    pub connected: bool,
    pub client_id: String,
    pub needs_renewal: bool,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Playlist {
    pub id: String,
    pub name: String,
}

#[derive(Clone)]
pub struct Spotify {
    file: SecretFile,
    accounts_url: String,
    api_url: String,
}

fn now() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0)
}

/// Kryptografisch zufällige Bytes vom Betriebssystem.
fn random_bytes<const N: usize>() -> Result<[u8; N], String> {
    use windows::Win32::Security::Cryptography::{BCRYPT_USE_SYSTEM_PREFERRED_RNG, BCryptGenRandom};
    let mut bytes = [0u8; N];
    unsafe { BCryptGenRandom(None, &mut bytes, BCRYPT_USE_SYSTEM_PREFERRED_RNG) }
        .ok()
        .map_err(|error| error.message())?;
    Ok(bytes)
}

fn is_valid_client_id(text: &str) -> bool {
    (20..=128).contains(&text.len()) && text.bytes().all(|b| b.is_ascii_alphanumeric())
}

impl Spotify {
    pub fn new(data_directory: &Path) -> Self {
        Self {
            file: SecretFile::new(data_directory, "spotify.enc"),
            accounts_url: "https://accounts.spotify.com".into(),
            api_url: "https://api.spotify.com".into(),
        }
    }

    fn client() -> Client {
        Client::new(Duration::from_secs(15))
    }

    pub fn status(&self) -> Result<Status, String> {
        let login: Login = self.file.load()?;
        let connected = !login.client_id.is_empty() && !login.refresh_token.is_empty();
        let complete = SCOPES.iter().all(|scope| login.scopes.iter().any(|granted| granted == scope));
        Ok(Status { connected, client_id: login.client_id, needs_renewal: connected && !complete })
    }

    pub fn disconnect(&self) -> Result<(), String> {
        self.file.delete()
    }

    /// Öffnet die Anmeldeseite und wartet auf die Rückmeldung im Browser.
    pub fn connect(&self, client_id: &str, open_browser: impl Fn(&str) -> Result<(), String>) -> Result<(), String> {
        let client_id = client_id.trim();
        if !is_valid_client_id(client_id) {
            return Err("Bitte trage eine gültige Spotify Client-ID ein.".into());
        }
        let verifier = URL_SAFE_NO_PAD.encode(random_bytes::<64>()?);
        let challenge = URL_SAFE_NO_PAD.encode(Sha256::digest(verifier.as_bytes()));
        let state = URL_SAFE_NO_PAD.encode(random_bytes::<32>()?);
        let listener = TcpListener::bind(CALLBACK_ADDRESS)
            .map_err(|_| "Der Anschluss 43821 für die Spotify-Anmeldung ist belegt.".to_string())?;
        let address = url::Url::parse_with_params(
            &format!("{}/authorize", self.accounts_url),
            [
                ("client_id", client_id),
                ("response_type", "code"),
                ("redirect_uri", REDIRECT_URI),
                ("state", &state),
                ("show_dialog", "true"),
                ("scope", &SCOPES.join(" ")),
                ("code_challenge_method", "S256"),
                ("code_challenge", &challenge),
            ],
        )
        .map_err(|error| error.to_string())?;
        open_browser(address.as_str())?;
        let code = wait_for_callback(&listener, &state, LOGIN_TIMEOUT)?;
        let token = self.request_token(&[
            ("client_id", client_id),
            ("grant_type", "authorization_code"),
            ("code", &code),
            ("redirect_uri", REDIRECT_URI),
            ("code_verifier", &verifier),
        ])?;
        let granted = token["scope"].as_str().map(String::from).unwrap_or_else(|| SCOPES.join(" "));
        self.file.save(&Login {
            client_id: client_id.into(),
            access_token: token["access_token"].as_str().unwrap_or_default().into(),
            refresh_token: token["refresh_token"].as_str().unwrap_or_default().into(),
            expires_at: now() + token["expires_in"].as_u64().unwrap_or(3600),
            scopes: granted.split_whitespace().map(String::from).collect(),
        })
    }

    fn request_token(&self, form: &[(&str, &str)]) -> Result<Value, String> {
        let response = Self::client().post(&format!("{}/api/token", self.accounts_url), &[], Body::Form(form))?;
        let data = response.json();
        if !response.is_success() || data["access_token"].as_str().is_none() {
            let reason = data["error_description"].as_str().or(data["error"].as_str());
            return Err(reason.unwrap_or("Spotify hat die Anmeldung abgelehnt.").chars().take(300).collect());
        }
        Ok(data)
    }

    fn access_token(&self) -> Result<String, String> {
        let mut login: Login = self.file.load()?;
        if login.client_id.is_empty() || login.refresh_token.is_empty() {
            return Err("Verbinde zuerst dein Spotify-Konto in den Einstellungen.".into());
        }
        if !login.access_token.is_empty() && login.expires_at > now() + 60 {
            return Ok(login.access_token);
        }
        let token = self
            .request_token(&[
                ("client_id", &login.client_id),
                ("grant_type", "refresh_token"),
                ("refresh_token", &login.refresh_token),
            ])
            .map_err(|error| format!("Spotify-Anmeldung abgelaufen. Bitte erneut verbinden. ({error})"))?;
        login.access_token = token["access_token"].as_str().unwrap_or_default().into();
        if let Some(renewed) = token["refresh_token"].as_str() {
            login.refresh_token = renewed.into();
        }
        login.expires_at = now() + token["expires_in"].as_u64().unwrap_or(3600);
        self.file.save(&login)?;
        Ok(login.access_token)
    }

    fn call(&self, path: &str, body: Option<&Value>) -> Result<Value, String> {
        let authorization = format!("Bearer {}", self.access_token()?);
        let headers = [("Authorization", authorization.as_str())];
        let url = format!("{}{path}", self.api_url);
        let response = match body {
            Some(value) => Self::client().post(&url, &headers, Body::Json(value))?,
            None => Self::client().get(&url, &headers)?,
        };
        if response.is_success() {
            return Ok(response.json());
        }
        let data = response.json();
        let message: String = data["error"]["message"]
            .as_str()
            .or(data["error_description"].as_str())
            .map(String::from)
            .unwrap_or_else(|| format!("HTTP {}", response.status))
            .chars()
            .take(240)
            .collect();
        Err(match response.status {
            401 => "Spotify-Anmeldung ist ungültig. Trenne die Verbindung und verbinde dein Konto erneut.".into(),
            403 if path.ends_with("/items") => format!(
                "Spotify hat das Hinzufügen abgelehnt (403: {message}). Prüfe, ob die Playlist dir gehört oder kollaborativ ist, die Spotify-App vom Entwicklerkonto mit Premium genutzt wird und dein Konto freigeschaltet ist. Bei einer alten Verbindung bitte „Spotify-Freigabe erneuern“ wählen."
            ),
            403 if path == "/v1/me" || path.starts_with("/v1/me/playlists") => format!(
                "Spotify blockiert den Kontozugriff (403: {message}). Der Entwickler der Spotify-App muss die Voraussetzungen von Spotify erfüllen und dein Konto als Testnutzer freischalten. Danach die Spotify-Verbindung trennen und erneut verbinden."
            ),
            403 => format!(
                "Spotify hat den API-Zugriff verweigert (403: {message}). Prüfe, ob der App-Entwickler Premium hat und dein Konto für die Spotify-App freigeschaltet ist."
            ),
            status => format!("Spotify antwortet mit {status}: {message}"),
        })
    }

    /// Eigene und kollaborative Playlists (höchstens 500).
    pub fn playlists(&self) -> Result<Vec<Playlist>, String> {
        let profile = self.call("/v1/me", None)?;
        let user = profile["id"]
            .as_str()
            .ok_or("Spotify konnte dein Konto nicht zuordnen. Erneuere die Spotify-Freigabe in den Einstellungen.")?;
        let mut playlists = Vec::new();
        let mut offset = 0;
        while playlists.len() < 500 {
            let page = self.call(&format!("/v1/me/playlists?limit=50&offset={offset}"), None)?;
            let items = page["items"].as_array().cloned().unwrap_or_default();
            for item in &items {
                let editable = item["owner"]["id"].as_str() == Some(user) || item["collaborative"] == true;
                if let (true, Some(id), Some(name)) = (editable, item["id"].as_str(), item["name"].as_str()) {
                    playlists.push(Playlist { id: id.into(), name: name.into() });
                }
            }
            if page["next"].is_null() || items.is_empty() {
                break;
            }
            offset += items.len();
        }
        Ok(playlists)
    }

    /// Fügt den laufenden Titel hinzu und liefert seinen Namen.
    pub fn add_current_track(&self, playlist_id: &str) -> Result<String, String> {
        if playlist_id.len() != 22 || !playlist_id.bytes().all(|b| b.is_ascii_alphanumeric()) {
            return Err("Wähle zuerst eine gültige Ziel-Playlist aus.".into());
        }
        let current = self.call("/v1/me/player/currently-playing", None)?;
        let item = &current["item"];
        if item.is_null() {
            return Err(
                "Spotify meldet gerade keinen aktuellen Titel. Starte einen Song in Spotify und versuche es erneut."
                    .into(),
            );
        }
        if item["type"] != "track" {
            return Err(
                "Der aktuelle Inhalt ist kein Musiktitel. Podcasts und Episoden können hier nicht gespeichert werden."
                    .into(),
            );
        }
        let uri = item["uri"].as_str().unwrap_or_default();
        if item["is_local"] == true || !uri.starts_with("spotify:track:") {
            return Err("Der aktuelle Titel ist eine lokale Datei und kann über Spotify nicht zu einer Playlist hinzugefügt werden.".into());
        }
        self.call(&format!("/v1/playlists/{playlist_id}/items"), Some(&json!({ "uris": [uri] })))?;
        Ok(item["name"].as_str().unwrap_or("Song").into())
    }
}

/// Nimmt die Weiterleitung des Browsers entgegen und liefert den Code.
fn wait_for_callback(listener: &TcpListener, state: &str, timeout: Duration) -> Result<String, String> {
    listener.set_nonblocking(true).map_err(|error| error.to_string())?;
    let deadline = Instant::now() + timeout;
    while Instant::now() < deadline {
        let Ok((mut stream, _)) = listener.accept() else {
            std::thread::sleep(Duration::from_millis(100));
            continue;
        };
        let _ = stream.set_nonblocking(false);
        let _ = stream.set_read_timeout(Some(Duration::from_secs(5)));
        let mut buffer = [0u8; 8192];
        let length = stream.read(&mut buffer).unwrap_or(0);
        let request = String::from_utf8_lossy(&buffer[..length]).into_owned();
        let target = request.split_whitespace().nth(1).unwrap_or("/");
        let Ok(address) = url::Url::parse(&format!("http://127.0.0.1{target}")) else { continue };
        if address.path() != "/callback" {
            respond(&mut stream, 404, "Nicht gefunden.");
            continue;
        }
        let value = |key: &str| address.query_pairs().find(|(name, _)| name == key).map(|(_, v)| v.into_owned());
        if value("state").as_deref() != Some(state) {
            respond(&mut stream, 400, "Anmeldung fehlgeschlagen. Du kannst dieses Fenster schließen.");
            return Err("Spotify-Anmeldung konnte aus Sicherheitsgründen nicht bestätigt werden.".into());
        }
        return match (value("error"), value("code")) {
            (None, Some(code)) => {
                respond(&mut stream, 200, "Spotify ist mit Engine Room verbunden. Du kannst dieses Fenster schließen.");
                Ok(code)
            }
            _ => {
                respond(&mut stream, 400, "Spotify-Verbindung nicht erteilt. Du kannst dieses Fenster schließen.");
                Err("Spotify-Zugriff wurde nicht freigegeben.".into())
            }
        };
    }
    Err("Spotify-Anmeldung abgelaufen. Bitte erneut verbinden.".into())
}

fn respond(stream: &mut std::net::TcpStream, status: u16, message: &str) {
    let page = format!(
        "<meta charset=\"utf-8\"><title>Engine Room</title><body style=\"font:16px Segoe UI,sans-serif;background:#111;color:#eee;padding:40px\"><h2>{message}</h2></body>"
    );
    let _ = write!(
        stream,
        "HTTP/1.1 {status} X\r\nContent-Type: text/html; charset=utf-8\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{page}",
        page.len()
    );
}

/// Sucht das Titelbild über die iTunes-Suche (nur, wenn erlaubt).
pub fn find_artwork(title: &str, artist: &str) -> Option<Vec<u8>> {
    let client = Client::new(Duration::from_secs(8));
    let term = format!("{artist} {title}");
    let address = url::Url::parse_with_params(
        "https://itunes.apple.com/search",
        [("term", term.trim()), ("entity", "song"), ("limit", "1")],
    )
    .ok()?;
    let found = client.get(address.as_str(), &[]).ok()?.json();
    let cover = found["results"][0]["artworkUrl100"].as_str()?.replace("100x100bb", "512x512bb");
    let image = client.get(&cover, &[]).ok()?;
    image.is_success().then_some(image.body)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::services::http::mock;

    fn service(name: &str, url: &str, expires_at: u64) -> (Spotify, std::path::PathBuf) {
        let folder = std::env::temp_dir().join(format!("dashboard-spotify-{name}-{}", std::process::id()));
        std::fs::create_dir_all(&folder).unwrap();
        let spotify =
            Spotify { file: SecretFile::new(&folder, "s.enc"), accounts_url: url.into(), api_url: url.into() };
        let login = Login {
            client_id: "a".repeat(32),
            access_token: "alt".into(),
            refresh_token: "auffrischen".into(),
            expires_at,
            scopes: SCOPES.iter().map(|s| s.to_string()).collect(),
        };
        spotify.file.save(&login).unwrap();
        (spotify, folder)
    }

    #[test]
    fn refreshes_the_token_and_lists_only_editable_playlists() {
        let server = mock::serve(vec![
            (200, r#"{"access_token":"neu","expires_in":3600}"#.into()),
            (200, r#"{"id":"ich"}"#.into()),
            (200, r#"{"items":[{"id":"1","name":"Meine","owner":{"id":"ich"}},{"id":"2","name":"Fremde","owner":{"id":"x"}},{"id":"3","name":"Gemeinsam","collaborative":true,"owner":{"id":"x"}}],"next":null}"#.into()),
        ]);
        let (spotify, folder) = service("listen", &server.url, 0);
        let names: Vec<_> = spotify.playlists().unwrap().into_iter().map(|p| p.name).collect();
        assert_eq!(names, ["Meine", "Gemeinsam"]);
        assert!(server.requests.lock().unwrap()[1].to_lowercase().contains("authorization: bearer neu"));
        assert!(spotify.status().unwrap().connected);
        spotify.disconnect().unwrap();
        assert_eq!(spotify.status().unwrap(), Status::default());
        std::fs::remove_dir_all(folder).unwrap();
    }

    #[test]
    fn adds_the_current_track_and_explains_errors() {
        let track = format!(r#"{{"item":{{"type":"track","name":"Lied","uri":"spotify:track:{}"}}}}"#, "a".repeat(22));
        let server = mock::serve(vec![
            (200, track.clone()),
            (201, "{}".into()),
            (200, r#"{"item":{"type":"episode"}}"#.into()),
            (200, track),
            (403, r#"{"error":{"message":"Forbidden"}}"#.into()),
        ]);
        let (spotify, folder) = service("titel", &server.url, now() + 9999);
        let playlist = "b".repeat(22);
        assert_eq!(spotify.add_current_track(&playlist).unwrap(), "Lied");
        assert!(server.requests.lock().unwrap()[1].contains("\"uris\":[\"spotify:track:"));
        assert!(spotify.add_current_track(&playlist).unwrap_err().contains("kein Musiktitel"));
        assert!(spotify.add_current_track(&playlist).unwrap_err().contains("403: Forbidden"));
        assert!(spotify.add_current_track("kurz").is_err());
        std::fs::remove_dir_all(folder).unwrap();
    }

    #[test]
    fn callback_requires_the_right_state() {
        let ask = |query: &'static str| {
            let listener = TcpListener::bind("127.0.0.1:0").unwrap();
            let url = format!("http://{}/callback?{query}", listener.local_addr().unwrap());
            let browser =
                std::thread::spawn(move || Client::new(Duration::from_secs(5)).get(&url, &[]).map(|r| r.status));
            let result = wait_for_callback(&listener, "richtig", Duration::from_secs(5));
            (result, browser.join().unwrap().unwrap())
        };
        assert_eq!(ask("state=richtig&code=abc"), (Ok("abc".into()), 200));
        assert_eq!(ask("state=falsch&code=abc").1, 400);
        assert!(ask("state=richtig&error=access_denied").0.is_err());
    }
}
