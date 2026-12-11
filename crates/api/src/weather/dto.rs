//! Wire formats of the weather routes.

use lar_domain::weather::{CurrentWeather, DayForecast, Forecast, HourForecast, Place};
use serde::Serialize;
use time::OffsetDateTime;
use time::format_description::well_known::Rfc3339;
use ts_rs::TS;

/// Body of `GET /api/v1/weather/forecast`. Temperatures in °C, wind in km/h. `condition` is
/// `clear`, `partlyCloudy`, `cloudy`, `fog`, `drizzle`, `rain`, `snow` or `thunderstorm`.
#[derive(Debug, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct ForecastDto {
    /// The place's IANA time zone: hours and days read in it.
    pub timezone: String,
    pub current: CurrentWeatherDto,
    pub hours: Vec<HourForecastDto>,
    pub days: Vec<DayForecastDto>,
}

/// The conditions now.
#[derive(Debug, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct CurrentWeatherDto {
    pub temperature_c: f64,
    pub feels_like_c: f64,
    pub humidity_percent: u8,
    pub wind_kmh: f64,
    pub condition: String,
    pub is_day: bool,
}

/// One hour ahead; `at` is RFC 3339 UTC.
#[derive(Debug, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct HourForecastDto {
    pub at: String,
    pub temperature_c: f64,
    pub condition: String,
    pub is_day: bool,
}

/// One day ahead; `date` is `YYYY-MM-DD` in the place's time zone.
#[derive(Debug, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct DayForecastDto {
    pub date: String,
    pub min_c: f64,
    pub max_c: f64,
    pub condition: String,
    pub precipitation_percent: Option<u8>,
}

/// A place found by name.
#[derive(Debug, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct PlaceDto {
    pub name: String,
    pub region: Option<String>,
    pub country: Option<String>,
    pub latitude: f64,
    pub longitude: f64,
}

fn rfc3339(t: std::time::SystemTime) -> String {
    OffsetDateTime::from(t).format(&Rfc3339).unwrap_or_default()
}

impl From<Forecast> for ForecastDto {
    fn from(f: Forecast) -> Self {
        Self {
            timezone: f.timezone,
            current: f.current.into(),
            hours: f.hours.into_iter().map(Into::into).collect(),
            days: f.days.into_iter().map(Into::into).collect(),
        }
    }
}

impl From<CurrentWeather> for CurrentWeatherDto {
    fn from(c: CurrentWeather) -> Self {
        Self {
            temperature_c: c.temperature_c,
            feels_like_c: c.feels_like_c,
            humidity_percent: c.humidity_percent,
            wind_kmh: c.wind_kmh,
            condition: c.condition.as_str().to_owned(),
            is_day: c.is_day,
        }
    }
}

impl From<HourForecast> for HourForecastDto {
    fn from(h: HourForecast) -> Self {
        Self {
            at: rfc3339(h.at),
            temperature_c: h.temperature_c,
            condition: h.condition.as_str().to_owned(),
            is_day: h.is_day,
        }
    }
}

impl From<DayForecast> for DayForecastDto {
    fn from(d: DayForecast) -> Self {
        Self {
            date: d.date,
            min_c: d.min_c,
            max_c: d.max_c,
            condition: d.condition.as_str().to_owned(),
            precipitation_percent: d.precipitation_percent,
        }
    }
}

impl From<Place> for PlaceDto {
    fn from(p: Place) -> Self {
        Self {
            name: p.name,
            region: p.region,
            country: p.country,
            latitude: p.coordinates.latitude(),
            longitude: p.coordinates.longitude(),
        }
    }
}
