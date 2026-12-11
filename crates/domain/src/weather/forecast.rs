use std::time::SystemTime;

use super::WeatherCondition;

/// The weather at a place: now, the next hours and the next days.
#[derive(Debug, Clone, PartialEq)]
pub struct Forecast {
    /// The place's IANA time zone, so hours and days read in its own local time.
    pub timezone: String,
    pub current: CurrentWeather,
    pub hours: Vec<HourForecast>,
    pub days: Vec<DayForecast>,
}

/// The conditions now.
#[derive(Debug, Clone, PartialEq)]
pub struct CurrentWeather {
    pub temperature_c: f64,
    pub feels_like_c: f64,
    pub humidity_percent: u8,
    pub wind_kmh: f64,
    pub condition: WeatherCondition,
    pub is_day: bool,
}

/// One hour ahead.
#[derive(Debug, Clone, PartialEq)]
pub struct HourForecast {
    pub at: SystemTime,
    pub temperature_c: f64,
    pub condition: WeatherCondition,
    pub is_day: bool,
}

/// One day ahead, `date` as `YYYY-MM-DD` in the place's time zone.
#[derive(Debug, Clone, PartialEq)]
pub struct DayForecast {
    pub date: String,
    pub min_c: f64,
    pub max_c: f64,
    pub condition: WeatherCondition,
    /// Highest chance of rain or snow in the day, when the service gives one.
    pub precipitation_percent: Option<u8>,
}
