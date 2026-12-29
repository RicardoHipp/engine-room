//! Wetter von Open-Meteo: Ort suchen, dann Vorhersage für vier Tage.

use std::time::Duration;

use serde_json::Value;

use super::http::Client;

pub const REFRESH: Duration = Duration::from_secs(15 * 60);

#[derive(Clone, Copy)]
pub struct Endpoints<'a> {
    pub geocoding: &'a str,
    pub forecast: &'a str,
}

pub const OPEN_METEO: Endpoints<'static> = Endpoints {
    geocoding: "https://geocoding-api.open-meteo.com/v1/search",
    forecast: "https://api.open-meteo.com/v1/forecast",
};

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Hour {
    /// "2026-12-29T14:00"
    pub time: String,
    pub temperature: Option<f64>,
    pub code: u32,
    pub rain_probability: f64,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Day {
    /// "2026-12-29"
    pub date: String,
    pub code: u32,
    pub high: f64,
    pub low: f64,
    pub rain_probability: f64,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Weather {
    pub city: String,
    pub temperature: f64,
    pub code: u32,
    pub wind_speed: f64,
    pub current_time: String,
    pub days: Vec<Day>,
    pub hours: Vec<Hour>,
}

impl Weather {
    /// Stunden von jetzt bis Mitternacht.
    pub fn hours_left_today(&self) -> Vec<&Hour> {
        let today = self.days.first().map_or("", |day| day.date.as_str());
        // "2026-12-29T14" lässt sich als Text vergleichen.
        let now = self.current_time.get(..13).unwrap_or_default();
        self.hours.iter().filter(|hour| hour.time.starts_with(today) && hour.time.get(..13) >= Some(now)).collect()
    }
}

pub fn fetch(city: &str, endpoints: Endpoints) -> Result<Weather, String> {
    let city = city.trim();
    if !(2..=80).contains(&city.chars().count()) {
        return Err("Bitte einen Ort mit 2 bis 80 Zeichen angeben.".into());
    }
    let client = Client::new(Duration::from_secs(10));
    let get = |base: &str, parameters: &[(&str, &str)]| -> Result<Value, String> {
        let url = url::Url::parse_with_params(base, parameters).map_err(|e| e.to_string())?;
        let response = client.get(url.as_str(), &[])?;
        if !response.is_success() {
            return Err(format!("Wetterdienst antwortet mit {}.", response.status));
        }
        Ok(response.json())
    };

    let places = get(endpoints.geocoding, &[("name", city), ("count", "1"), ("language", "de"), ("format", "json")])?;
    let place = places["results"].get(0).ok_or_else(|| format!("Für „{city}“ wurde kein Ort gefunden."))?;
    let coordinate = |key: &str| place[key].as_f64().map(|v| v.to_string()).ok_or("Ort ohne Koordinaten".to_string());
    let (latitude, longitude) = (coordinate("latitude")?, coordinate("longitude")?);

    let forecast = get(
        endpoints.forecast,
        &[
            ("latitude", &latitude),
            ("longitude", &longitude),
            ("current", "temperature_2m,apparent_temperature,weather_code,wind_speed_10m"),
            ("hourly", "temperature_2m,weather_code,precipitation_probability"),
            ("daily", "weather_code,temperature_2m_max,temperature_2m_min,precipitation_probability_max"),
            ("timezone", "auto"),
            ("forecast_days", "4"),
        ],
    )?;
    let name =
        ["name", "admin1", "country"].iter().filter_map(|key| place[*key].as_str()).collect::<Vec<_>>().join(", ");
    parse_forecast(name, &forecast).ok_or_else(|| "Wetterdaten sind unvollständig.".into())
}

fn parse_forecast(city: String, forecast: &Value) -> Option<Weather> {
    let current = &forecast["current"];
    let daily = &forecast["daily"];
    let hourly = &forecast["hourly"];
    let number = |value: &Value| value.as_f64().unwrap_or(0.0);
    let days = daily["time"]
        .as_array()?
        .iter()
        .enumerate()
        .map(|(i, date)| Day {
            date: date.as_str().unwrap_or_default().into(),
            code: number(&daily["weather_code"][i]) as u32,
            high: number(&daily["temperature_2m_max"][i]),
            low: number(&daily["temperature_2m_min"][i]),
            rain_probability: number(&daily["precipitation_probability_max"][i]),
        })
        .collect();
    let hours = hourly["time"]
        .as_array()
        .into_iter()
        .flatten()
        .enumerate()
        .map(|(i, time)| Hour {
            time: time.as_str().unwrap_or_default().into(),
            temperature: hourly["temperature_2m"][i].as_f64(),
            code: number(&hourly["weather_code"][i]) as u32,
            rain_probability: number(&hourly["precipitation_probability"][i]),
        })
        .collect();
    Some(Weather {
        city,
        temperature: current["temperature_2m"].as_f64()?,
        code: number(&current["weather_code"]) as u32,
        wind_speed: number(&current["wind_speed_10m"]),
        current_time: current["time"].as_str().unwrap_or_default().into(),
        days,
        hours,
    })
}

pub fn description(code: u32) -> &'static str {
    match code {
        0 => "Klar",
        1 | 2 => "Überwiegend klar",
        3 => "Bewölkt",
        45 | 48 => "Neblig",
        51 | 53 | 55 | 56 | 57 => "Nieselregen",
        61 | 63 | 65 | 66 | 67 | 80 | 81 | 82 => "Regen",
        71 | 73 | 75 | 77 | 85 | 86 => "Schnee",
        95 | 96 | 99 => "Gewitter",
        _ => "Wetter",
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::services::http::mock;

    #[test]
    fn looks_up_the_city_and_reads_the_forecast() {
        let places = r#"{"results":[{"name":"Hamburg","admin1":"Hamburg","country":"Deutschland","latitude":53.6,"longitude":10.0}]}"#;
        let forecast = r#"{"current":{"time":"2026-12-29T14:00","temperature_2m":3.4,"weather_code":61,"wind_speed_10m":12.0},
            "daily":{"time":["2026-12-29"],"weather_code":[61],"temperature_2m_max":[5.0],"temperature_2m_min":[-1.0],"precipitation_probability_max":[80]},
            "hourly":{"time":["2026-12-29T15:00"],"temperature_2m":[4.0],"weather_code":[3],"precipitation_probability":[20]}}"#;
        let server = mock::serve(vec![(200, places.into()), (200, forecast.into())]);
        let weather = fetch("Hamburg", Endpoints { geocoding: &server.url, forecast: &server.url }).unwrap();
        assert_eq!(weather.city, "Hamburg, Hamburg, Deutschland");
        assert_eq!(weather.days[0].low, -1.0);
        assert_eq!(weather.hours[0].temperature, Some(4.0));
        assert_eq!(description(weather.code), "Regen");
        assert!(server.requests.lock().unwrap()[1].contains("latitude=53.6"));
    }

    #[test]
    fn unknown_city_and_bad_input_are_reported() {
        let server = mock::serve(vec![(200, "{}".into())]);
        let endpoints = Endpoints { geocoding: &server.url, forecast: &server.url };
        assert!(fetch("Nirgendwo", endpoints).unwrap_err().contains("kein Ort"));
        assert!(fetch("a", endpoints).is_err());
    }
}
