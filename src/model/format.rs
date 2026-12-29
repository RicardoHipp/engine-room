//! Zahlen und Zeiten für die Anzeige.

pub fn bytes(value: u64) -> String {
    const UNITS: [&str; 5] = ["B", "KB", "MB", "GB", "TB"];
    if value == 0 {
        return "0 B".into();
    }
    let unit = ((value as f64).ln() / 1024f64.ln()).floor().min(4.0) as usize;
    let scaled = value as f64 / 1024f64.powi(unit as i32);
    let decimals = if unit >= 3 { 1 } else { 0 };
    format!("{scaled:.decimals$} {}", UNITS[unit])
}

pub fn rate(bytes_per_second: f64) -> String {
    format!("{:.2} MB/s", bytes_per_second.max(0.0) / 1024.0 / 1024.0)
}

pub fn uptime(seconds: u64, english: bool) -> String {
    let days = seconds / 86_400;
    let hours = seconds % 86_400 / 3600;
    let minutes = seconds % 3600 / 60;
    match (days > 0, english) {
        (true, false) => format!("{days} T {hours} Std"),
        (true, true) => format!("{days} d {hours} hr"),
        (false, false) => format!("{hours} Std {minutes} Min"),
        (false, true) => format!("{hours} hr {minutes} min"),
    }
}

/// Ergänzt `https://` und lässt nur gefahrlose Web-Adressen durch.
pub fn web_url(input: &str) -> Option<String> {
    let trimmed = input.trim();
    if trimmed.is_empty() {
        return None;
    }
    let has_scheme = trimmed.split_once(':').is_some_and(|(scheme, _)| {
        !scheme.is_empty()
            && scheme.chars().all(|c| c.is_ascii_alphanumeric() || "+.-".contains(c))
            && scheme.starts_with(|c: char| c.is_ascii_alphabetic())
    });
    let candidate = if has_scheme { trimmed.to_string() } else { format!("https://{trimmed}") };
    let parsed = url::Url::parse(&candidate).ok()?;
    let safe = matches!(parsed.scheme(), "http" | "https")
        && parsed.host_str().is_some()
        && parsed.username().is_empty()
        && parsed.password().is_none();
    safe.then(|| parsed.to_string())
}

pub fn google_search_url(query: &str) -> String {
    url::Url::parse_with_params("https://www.google.com/search", [("q", query)]).map(String::from).unwrap_or_default()
}

/// Ziel der SideBrows-Adresszeile: Adresse oder Google-Suche, nur HTTPS.
pub fn browser_target(input: &str) -> Result<String, &'static str> {
    const INVALID: &str = "Bitte Suchtext oder gültige Webadresse eingeben";
    let value = input.trim();
    if value.is_empty() {
        return Err(INVALID);
    }
    let lower = value.to_lowercase();
    let target = if lower.starts_with("http://") || lower.starts_with("https://") {
        value.to_string()
    } else if value.contains(char::is_whitespace) || lower == "localhost" || !value.contains('.') {
        google_search_url(value)
    } else {
        format!("https://{value}")
    };
    let parsed = url::Url::parse(&target).map_err(|_| INVALID)?;
    if parsed.scheme() != "https" {
        return Err("SideBrows öffnet nur HTTPS-Seiten");
    }
    Ok(parsed.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn formats_like_sidekick() {
        assert_eq!(bytes(0), "0 B");
        assert_eq!(bytes(1536), "2 KB");
        assert_eq!(bytes(16 * 1024 * 1024 * 1024), "16.0 GB");
        assert_eq!(rate(1_572_864.0), "1.50 MB/s");
        assert_eq!(uptime(90_000, false), "1 T 1 Std");
        assert_eq!(uptime(3_660, true), "1 hr 1 min");
    }

    #[test]
    fn only_safe_web_addresses() {
        assert_eq!(web_url("youtube.com").as_deref(), Some("https://youtube.com/"));
        assert!(web_url("javascript:alert(1)").is_none());
        assert!(web_url("file:///c:/x").is_none());
        assert!(web_url("https://user:pw@example.com").is_none());
    }

    #[test]
    fn address_bar_searches_or_navigates() {
        assert!(browser_target("rust egui").unwrap().starts_with("https://www.google.com/search?q=rust+egui"));
        assert_eq!(browser_target("heise.de").unwrap(), "https://heise.de/");
        assert!(browser_target("http://heise.de").is_err());
    }
}
