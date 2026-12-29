//! Webseiten-Symbole und der Hinweis auf neue Versionen.

use std::time::Duration;

use super::http::Client;

const RELEASES_URL: &str = "https://api.github.com/repos/RicardoHipp/engine-room/releases/latest";
pub const RELEASES_PAGE: &str = "https://github.com/RicardoHipp/engine-room/releases/latest";
/// Seite des Originals.
pub const PROJECT_PAGE: &str = "https://github.com/PilzNagel/Sidekick-Monitor";

/// Sucht das Symbol an den üblichen Stellen der Webseite.
pub fn favicon(page: &str) -> Option<Vec<u8>> {
    let origin = url::Url::parse(page).ok()?.origin().ascii_serialization();
    let client = Client::new(Duration::from_secs(8));
    ["favicon.ico", "favicon.png", "apple-touch-icon.png"].iter().find_map(|file| {
        let response = client.get(&format!("{origin}/{file}"), &[]).ok()?;
        (response.is_success() && image::guess_format(&response.body).is_ok()).then_some(response.body)
    })
}

/// Neueste veröffentlichte Version, falls sie neuer als diese ist.
pub fn newer_version() -> Result<Option<String>, String> {
    let response =
        Client::new(Duration::from_secs(8)).get(RELEASES_URL, &[("Accept", "application/vnd.github+json")])?;
    // Noch nichts veröffentlicht.
    if response.status == 404 {
        return Ok(None);
    }
    let release = response.json();
    let latest = release["tag_name"].as_str().filter(|_| response.is_success()).ok_or("Keine Version erhalten")?;
    let latest = latest.trim_start_matches('v');
    Ok(is_newer(latest, env!("CARGO_PKG_VERSION")).then(|| latest.to_string()))
}

fn is_newer(candidate: &str, current: &str) -> bool {
    let numbers = |text: &str| -> Vec<u32> { text.split('.').map(|part| part.parse().unwrap_or(0)).collect() };
    numbers(candidate) > numbers(current)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn compares_versions_by_number() {
        assert!(is_newer("1.0.12", "1.0.11"));
        assert!(is_newer("1.1.0", "1.0.99"));
        assert!(!is_newer("1.0.9", "1.0.11"));
        assert!(!is_newer("1.0.11", "1.0.11"));
    }
}
