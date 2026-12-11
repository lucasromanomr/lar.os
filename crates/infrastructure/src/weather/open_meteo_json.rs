//! Open-Meteo's JSON answers (forecast with `timeformat=unixtime`, geocoding search) turned
//! into domain values. Hours or days with a missing number are skipped rather than guessed.

use std::time::{Duration, SystemTime, UNIX_EPOCH};

use lar_domain::DomainError;
use lar_domain::weather::{
    Coordinates, CurrentWeather, DayForecast, Forecast, HourForecast, Place, WeatherCondition,
};
use serde::Deserialize;
use time::OffsetDateTime;

#[derive(Deserialize)]
pub(super) struct ForecastJson {
    utc_offset_seconds: i64,
    timezone: String,
    current: CurrentJson,
    hourly: HourlyJson,
    daily: DailyJson,
}

#[derive(Deserialize)]
struct CurrentJson {
    temperature_2m: f64,
    apparent_temperature: f64,
    relative_humidity_2m: f64,
    is_day: u8,
    weather_code: u16,
    wind_speed_10m: f64,
}

#[derive(Deserialize)]
struct HourlyJson {
    time: Vec<i64>,
    temperature_2m: Vec<Option<f64>>,
    weather_code: Vec<Option<u16>>,
    is_day: Vec<Option<u8>>,
}

#[derive(Deserialize)]
struct DailyJson {
    time: Vec<i64>,
    weather_code: Vec<Option<u16>>,
    temperature_2m_max: Vec<Option<f64>>,
    temperature_2m_min: Vec<Option<f64>>,
    #[serde(default)]
    precipitation_probability_max: Vec<Option<f64>>,
}

#[derive(Deserialize)]
pub(super) struct SearchJson {
    #[serde(default)]
    results: Vec<PlaceJson>,
}

#[derive(Deserialize)]
struct PlaceJson {
    name: String,
    latitude: f64,
    longitude: f64,
    country: Option<String>,
    admin1: Option<String>,
}

fn at(seconds: i64) -> SystemTime {
    UNIX_EPOCH + Duration::from_secs(u64::try_from(seconds).unwrap_or(0))
}

/// `YYYY-MM-DD` of `seconds` in a zone `offset` seconds from UTC.
fn local_date(seconds: i64, offset: i64) -> Option<String> {
    let day = OffsetDateTime::from_unix_timestamp(seconds.checked_add(offset)?)
        .ok()?
        .date();
    Some(format!(
        "{:04}-{:02}-{:02}",
        day.year(),
        u8::from(day.month()),
        day.day()
    ))
}

#[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
fn percent(value: f64) -> u8 {
    value.clamp(0.0, 100.0).round() as u8
}

impl ForecastJson {
    pub(super) fn into_forecast(self) -> Forecast {
        let c = self.current;
        let h = self.hourly;
        let hours = (0..h.time.len())
            .filter_map(|i| {
                Some(HourForecast {
                    at: at(h.time[i]),
                    temperature_c: (*h.temperature_2m.get(i)?)?,
                    condition: WeatherCondition::from_wmo((*h.weather_code.get(i)?)?),
                    is_day: h.is_day.get(i).copied().flatten().unwrap_or(1) == 1,
                })
            })
            .collect();
        let d = self.daily;
        let offset = self.utc_offset_seconds;
        let days = (0..d.time.len())
            .filter_map(|i| {
                Some(DayForecast {
                    date: local_date(d.time[i], offset)?,
                    min_c: (*d.temperature_2m_min.get(i)?)?,
                    max_c: (*d.temperature_2m_max.get(i)?)?,
                    condition: WeatherCondition::from_wmo((*d.weather_code.get(i)?)?),
                    precipitation_percent: d
                        .precipitation_probability_max
                        .get(i)
                        .copied()
                        .flatten()
                        .map(percent),
                })
            })
            .collect();
        Forecast {
            timezone: self.timezone,
            current: CurrentWeather {
                temperature_c: c.temperature_2m,
                feels_like_c: c.apparent_temperature,
                humidity_percent: percent(c.relative_humidity_2m),
                wind_kmh: c.wind_speed_10m,
                condition: WeatherCondition::from_wmo(c.weather_code),
                is_day: c.is_day == 1,
            },
            hours,
            days,
        }
    }
}

impl SearchJson {
    /// The places found; one with impossible coordinates is dropped.
    pub(super) fn into_places(self) -> Vec<Place> {
        self.results
            .into_iter()
            .filter_map(|p| {
                Some(Place {
                    name: p.name,
                    region: p.admin1,
                    country: p.country,
                    coordinates: Coordinates::new(p.latitude, p.longitude).ok()?,
                })
            })
            .collect()
    }
}

/// Parses a body; a refusal (`{"error": true, ...}`) or a broken answer is an external error.
pub(super) fn parse<T: for<'de> Deserialize<'de>>(body: &[u8]) -> Result<T, DomainError> {
    serde_json::from_slice(body).map_err(|e| DomainError::external("open-meteo", e))
}

#[cfg(test)]
mod tests {
    use super::*;

    const FORECAST: &[u8] = include_bytes!("../../tests/fixtures/weather/forecast.json");
    const SEARCH: &[u8] = include_bytes!("../../tests/fixtures/weather/search.json");

    #[test]
    fn reads_a_forecast() {
        let forecast = parse::<ForecastJson>(FORECAST).unwrap().into_forecast();
        assert_eq!(forecast.timezone, "America/Sao_Paulo");
        assert_eq!(forecast.current.condition, WeatherCondition::PartlyCloudy);
        assert_eq!(forecast.current.humidity_percent, 68);
        assert!(forecast.current.is_day);
        // The third hour has no temperature: skipped, not zero.
        assert_eq!(forecast.hours.len(), 2);
        assert_eq!(forecast.hours[1].condition, WeatherCondition::Rain);
        assert_eq!(forecast.days[0].date, "2026-12-12");
        assert_eq!(forecast.days[0].precipitation_percent, Some(80));
        assert_eq!(forecast.days[1].precipitation_percent, None);
    }

    #[test]
    fn reads_places_and_drops_impossible_ones() {
        let places = parse::<SearchJson>(SEARCH).unwrap().into_places();
        assert_eq!(places.len(), 2);
        assert_eq!(places[0].region.as_deref(), Some("São Paulo"));
        assert_eq!(places[0].coordinates.latitude(), -22.91);
        assert!(parse::<SearchJson>(b"{}").unwrap().into_places().is_empty());
    }

    #[test]
    fn a_refusal_is_not_a_forecast() {
        assert!(parse::<ForecastJson>(br#"{"error":true,"reason":"limit"}"#).is_err());
    }
}
