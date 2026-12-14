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

/// Zones whose list names no town the geocoder knows (a whole state, an island, a peak).
const TOWN_FOR: &[(&str, &str)] = &[
    ("MLK01", "Melaka"),
    ("PNG01", "George Town"),
    ("JHR01", "Mersing"),
    ("KDH07", "Gurun"),
    ("SWK03", "Bintulu"),
    ("SWK09", "Lawas"),
    ("TRG02", "Jerteh"),
    ("TRG03", "Kuala Berang"),
    ("SGRD01", "Kuala Kubu Bharu"),
    ("SGRD09", "Banting"),
];

/// Towns to try for a zone, best first: a set town if it has one, then each place in its list
/// with JAKIM's wording removed ("Daerah", "Bandar", "(Timur)", "Kg" for Kampung, …).
pub fn towns_of(code: &str, places: &str) -> Vec<String> {
    let mut out: Vec<String> = TOWN_FOR.iter().filter(|(c, _)| *c == code).map(|(_, t)| (*t).to_string()).collect();
    for place in places.split(',') {
        let mut p = String::new();
        let mut depth = 0;
        for ch in place.chars() {
            match ch {
                '(' => depth += 1,
                ')' => depth -= 1,
                c if depth == 0 => p.push(c),
                _ => {}
            }
        }
        let mut p = p.trim().to_string();
        for prefix in ["Seluruh Negeri ", "SELURUH NEGERI ", "Daerah ", "Bandar ", "Bahagian ", "Jajahan Kecil ", "Mukim ", "Zon Khas"] {
            if let Some(rest) = p.strip_prefix(prefix) {
                p = rest.trim().to_string();
            }
        }
        let p = p.replace("Kg ", "Kampung ").replace("Sg. ", "Sungai ").replace("S.Alam", "Shah Alam");
        let p = p.split_whitespace().collect::<Vec<_>>().join(" ");
        if !p.is_empty() && !out.contains(&p) {
            out.push(p);
        }
    }
    out
}

/// The state names the geocoder gives for a zone (its code's first three letters).
pub fn state_names(code: &str) -> &'static [&'static str] {
    match code.get(..3).unwrap_or("") {
        "JHR" => &["Johor"],
        "KDH" => &["Kedah"],
        "KTN" => &["Kelantan"],
        "MLK" => &["Melaka", "Malacca"],
        "NGS" => &["Negeri Sembilan"],
        "PHG" => &["Pahang"],
        "PLS" => &["Perlis"],
        "PNG" => &["Penang", "Pulau Pinang"],
        "PRK" => &["Perak"],
        "SBH" => &["Sabah"],
        "SGR" => &["Selangor"],
        "SWK" => &["Sarawak"],
        "TRG" => &["Terengganu"],
        "WLY" => &["Kuala Lumpur", "Putrajaya", "Labuan"],
        _ => &[],
    }
}

/// The geocoding request for a Malaysian town.
pub fn geocode_url(town: &str) -> String {
    let name: String = town
        .bytes()
        .map(|b| if b.is_ascii_alphanumeric() { (b as char).to_string() } else { format!("%{b:02X}") })
        .collect();
    format!("https://geocoding-api.open-meteo.com/v1/search?name={name}&count=5&language=en&format=json&countryCode=MY")
}

/// The first result in one of the zone's states, as latitude and longitude: "Rompin" is also a
/// town in Negeri Sembilan, but Pahang's zone wants Kuala Rompin.
pub fn parse_geocode_in(body: &str, states: &[&str]) -> Option<(f64, f64)> {
    let v: serde_json::Value = serde_json::from_str(body).ok()?;
    let r = v.get("results")?.as_array()?.iter().find(|r| {
        let admin = r.get("admin1").and_then(serde_json::Value::as_str).unwrap_or("").to_lowercase();
        states.iter().any(|s| admin.contains(&s.to_lowercase()))
    })?;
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
    fn every_zone_has_plain_town_names() {
        for (code, places) in crate::prayer_zones::ZONES {
            let towns = towns_of(code, places);
            assert!(!towns.is_empty(), "{code}");
            for t in &towns {
                let bad = ["Seluruh", "SELURUH", "Bahagian", "Zon Khas", "Daerah", "(", ")"];
                assert!(!bad.iter().any(|b| t.contains(b)), "{code}: {t}");
            }
            assert!(!state_names(code).is_empty(), "{code}");
        }
        assert_eq!(towns_of("MLK01", "SELURUH NEGERI MELAKA")[0], "Melaka");
        assert_eq!(towns_of("SBH04", "Bandar Tawau, Balong")[..2], ["Tawau", "Balong"]);
        assert_eq!(towns_of("PRK05", "Kg Gajah, Teluk Intan")[0], "Kampung Gajah");
        assert_eq!(towns_of("SGR01", "Gombak, Petaling, Sepang, Hulu Langat, Hulu Selangor, S.Alam")[5], "Shah Alam");
        // The geocoder finds no town called "Hulu Selangor" or "Kuala Langat" (districts).
        assert_eq!(towns_of("SGRD01", "Hulu Selangor")[0], "Kuala Kubu Bharu");
        assert_eq!(towns_of("SGRD09", "Kuala Langat")[0], "Banting");
    }

    #[test]
    fn geocode_takes_the_match_in_the_zones_state() {
        let body = r#"{"results":[{"name":"Rompin","latitude":2.7,"longitude":102.5,"admin1":"Negeri Sembilan"},
            {"name":"Kuala Rompin","latitude":2.81,"longitude":103.48,"admin1":"Pahang"}]}"#;
        assert_eq!(parse_geocode_in(body, state_names("PHG07")), Some((2.81, 103.48)));
        assert_eq!(parse_geocode_in(body, state_names("KDH01")), None);
    }

    #[test]
    fn town_is_the_zones_first_place() {
        assert_eq!(town_of("Gombak, Petaling, Sepang, Hulu Langat, Hulu Selangor, S.Alam"), "Gombak");
        assert_eq!(town_of("Kuala Lumpur, Putrajaya"), "Kuala Lumpur");
        assert_eq!(town_of("Labuan"), "Labuan");
    }

    #[test]
    fn geocode_request_and_answer() {
        assert!(geocode_url("Kuala Lumpur").contains("name=Kuala%20Lumpur&count=5"));
        assert!(geocode_url("Gombak").ends_with("countryCode=MY"));
        let body = r#"{"results":[{"name":"Gombak Setia","latitude":3.24177,"longitude":101.53296,"admin1":"Selangor"}]}"#;
        assert_eq!(parse_geocode_in(body, &["Selangor"]), Some((3.24177, 101.53296)));
        assert_eq!(parse_geocode_in(r#"{"generationtime_ms":0.1}"#, &["Selangor"]), None); // town not found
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
