//! Weather on the PC page (PC page design): for the prayer zone's main town, from Open-Meteo
//! (free, no account) through Windows' curl, like the prayer download. Only the town name and,
//! once found, its coordinates leave the PC.

use serde::Serialize;

#[derive(Serialize, Debug, Clone, PartialEq)]
pub struct WeatherView {
    pub town: String,
    /// Whole degrees Celsius now, and today's high and low.
    pub temp: i32,
    pub high: i32,
    pub low: i32,
    /// "Partly cloudy", "Rain", …
    pub text: String,
    /// Today's highest chance of rain, %.
    pub rain: Option<u32>,
}

/// The first place in a JAKIM zone's list: "Gombak" for "Gombak, Petaling, Sepang, …".
pub fn town_of(places: &str) -> String {
    places.split(',').next().unwrap_or(places).trim().to_string()
}

/// The geocoding request for a Malaysian town.
pub fn geocode_url(town: &str) -> String {
    let name: String = town
        .bytes()
        .map(|b| if b.is_ascii_alphanumeric() { (b as char).to_string() } else { format!("%{b:02X}") })
        .collect();
    format!("https://geocoding-api.open-meteo.com/v1/search?name={name}&count=1&language=en&format=json&countryCode=MY")
}

/// The first result's latitude and longitude.
pub fn parse_geocode(body: &str) -> Option<(f64, f64)> {
    let v: serde_json::Value = serde_json::from_str(body).ok()?;
    let r = v.get("results")?.get(0)?;
    Some((r.get("latitude")?.as_f64()?, r.get("longitude")?.as_f64()?))
}

/// Now and today, in Malaysian time.
pub fn forecast_url(lat: f64, lon: f64) -> String {
    format!(
        "https://api.open-meteo.com/v1/forecast?latitude={lat:.3}&longitude={lon:.3}&current=temperature_2m,weather_code\
         &daily=temperature_2m_max,temperature_2m_min,precipitation_probability_max&timezone=Asia%2FKuala_Lumpur&forecast_days=1"
    )
}

pub fn parse_forecast(town: &str, body: &str) -> Option<WeatherView> {
    let v: serde_json::Value = serde_json::from_str(body).ok()?;
    let now = v.get("current")?;
    let day = v.get("daily")?;
    let first = |k: &str| day.get(k)?.get(0)?.as_f64();
    Some(WeatherView {
        town: town.to_string(),
        temp: now.get("temperature_2m")?.as_f64()?.round() as i32,
        high: first("temperature_2m_max")?.round() as i32,
        low: first("temperature_2m_min")?.round() as i32,
        text: words(now.get("weather_code")?.as_u64()?).to_string(),
        rain: first("precipitation_probability_max").map(|p| p.round() as u32),
    })
}

/// Plain words for a WMO weather code.
pub fn words(code: u64) -> &'static str {
    match code {
        0 => "Clear",
        1 | 2 => "Partly cloudy",
        3 => "Cloudy",
        45 | 48 => "Fog",
        51..=57 => "Drizzle",
        61..=67 => "Rain",
        80..=82 => "Showers",
        95..=99 => "Thunderstorms",
        _ => "Cloudy",
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn town_is_the_zones_first_place() {
        assert_eq!(town_of("Gombak, Petaling, Sepang, Hulu Langat, Hulu Selangor, S.Alam"), "Gombak");
        assert_eq!(town_of("Kuala Lumpur, Putrajaya"), "Kuala Lumpur");
        assert_eq!(town_of("Labuan"), "Labuan");
    }

    #[test]
    fn geocode_request_and_answer() {
        assert!(geocode_url("Kuala Lumpur").contains("name=Kuala%20Lumpur&count=1"));
        assert!(geocode_url("Gombak").ends_with("countryCode=MY"));
        let body = r#"{"results":[{"name":"Gombak Setia","latitude":3.24177,"longitude":101.53296,"country_code":"MY"}]}"#;
        assert_eq!(parse_geocode(body), Some((3.24177, 101.53296)));
        assert_eq!(parse_geocode(r#"{"generationtime_ms":0.1}"#), None); // town not found
    }

    #[test]
    fn forecast_is_read() {
        let body = r#"{"current":{"time":"2026-12-02T14:15","temperature_2m":29.5,"weather_code":53},
            "daily":{"time":["2026-12-02"],"temperature_2m_max":[31.6],"temperature_2m_min":[20.6],"precipitation_probability_max":[85]}}"#;
        let w = parse_forecast("Gombak", body).unwrap();
        assert_eq!((w.temp, w.high, w.low, w.text.as_str(), w.rain), (30, 32, 21, "Drizzle", Some(85)));
        assert_eq!(parse_forecast("Gombak", "{\"error\":true}"), None);
    }

    #[test]
    fn weather_words() {
        assert_eq!((words(0), words(2), words(3), words(63), words(81), words(96)), ("Clear", "Partly cloudy", "Cloudy", "Rain", "Showers", "Thunderstorms"));
    }

    #[test]
    fn forecast_url_has_malaysian_time() {
        let u = forecast_url(3.24177, 101.53296);
        assert!(u.contains("latitude=3.242&longitude=101.533"));
        assert!(u.contains("timezone=Asia%2FKuala_Lumpur"));
    }
}
