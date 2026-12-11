//! The weather service: Open-Meteo (free, no key; data under CC BY 4.0, credited in the UI).
//! Forecasts are kept for 15 minutes per point, so many widgets and devices showing the same
//! city cost one request, and the free daily limit is never near.

use std::collections::HashMap;
use std::sync::Mutex;
use std::time::{Duration, Instant};

use async_trait::async_trait;
use lar_domain::DomainError;
use lar_domain::weather::{Coordinates, Forecast, Place, PlaceQuery, WeatherSource};

use super::open_meteo_json::{ForecastJson, SearchJson, parse};

const FORECAST_URL: &str = "https://api.open-meteo.com/v1/forecast";
const SEARCH_URL: &str = "https://geocoding-api.open-meteo.com/v1/search";
const KEEP: Duration = Duration::from_secs(15 * 60);
/// Points kept at once; the oldest goes first.
const MAX_KEPT: usize = 32;
/// Largest answer read (a week of forecast is about 5 KB).
const BODY_LIMIT: usize = 256 * 1024;

type Kept = HashMap<(i32, i32), (Instant, Forecast)>;

/// Open-Meteo over HTTPS, with a short in-memory cache of forecasts.
#[derive(Debug)]
pub struct OpenMeteo {
    http: reqwest::Client,
    kept: Mutex<Kept>,
}

impl OpenMeteo {
    pub fn new() -> Result<Self, DomainError> {
        crate::certificates::install_crypto_provider();
        let http = reqwest::Client::builder()
            .timeout(Duration::from_secs(8))
            .connect_timeout(Duration::from_secs(4))
            .user_agent("LarOS weather widget")
            .build()
            .map_err(|e| DomainError::external("http client", e))?;
        Ok(Self {
            http,
            kept: Mutex::new(HashMap::new()),
        })
    }

    fn cached(&self, key: (i32, i32)) -> Option<Forecast> {
        let kept = self.kept.lock().ok()?;
        kept.get(&key)
            .filter(|(when, _)| when.elapsed() < KEEP)
            .map(|(_, forecast)| forecast.clone())
    }

    fn keep(&self, key: (i32, i32), forecast: &Forecast) {
        let Ok(mut kept) = self.kept.lock() else { return };
        kept.retain(|_, (when, _)| when.elapsed() < KEEP);
        if kept.len() >= MAX_KEPT
            && let Some(oldest) = kept.iter().min_by_key(|(_, (when, _))| *when).map(|(k, _)| *k)
        {
            kept.remove(&oldest);
        }
        kept.insert(key, (Instant::now(), forecast.clone()));
    }

    async fn get(&self, url: &str, query: &[(&str, String)]) -> Result<Vec<u8>, DomainError> {
        let mut res = self
            .http
            .get(url)
            .query(query)
            .send()
            .await
            .map_err(|_| unavailable())?;
        if !res.status().is_success() {
            tracing::warn!(status = %res.status(), "open-meteo refused the request");
            return Err(unavailable());
        }
        let mut body = Vec::new();
        while let Some(chunk) = res.chunk().await.map_err(|_| unavailable())? {
            if body.len() + chunk.len() > BODY_LIMIT {
                return Err(DomainError::external("open-meteo", "answer too large"));
            }
            body.extend_from_slice(&chunk);
        }
        Ok(body)
    }
}

fn unavailable() -> DomainError {
    DomainError::unavailable_rule("weather_unavailable", "the weather service could not be reached")
}

#[async_trait]
impl WeatherSource for OpenMeteo {
    async fn forecast(&self, at: Coordinates) -> Result<Forecast, DomainError> {
        if let Some(forecast) = self.cached(at.key()) {
            return Ok(forecast);
        }
        let query = [
            ("latitude", at.latitude().to_string()),
            ("longitude", at.longitude().to_string()),
            (
                "current",
                "temperature_2m,apparent_temperature,relative_humidity_2m,is_day,weather_code,wind_speed_10m"
                    .into(),
            ),
            ("hourly", "temperature_2m,weather_code,is_day".into()),
            (
                "daily",
                "weather_code,temperature_2m_max,temperature_2m_min,precipitation_probability_max".into(),
            ),
            ("timezone", "auto".into()),
            ("timeformat", "unixtime".into()),
            ("forecast_days", "7".into()),
            ("forecast_hours", "24".into()),
        ];
        let body = self.get(FORECAST_URL, &query).await?;
        let forecast = parse::<ForecastJson>(&body)?.into_forecast();
        self.keep(at.key(), &forecast);
        Ok(forecast)
    }

    async fn search(&self, query: &PlaceQuery, language: &str) -> Result<Vec<Place>, DomainError> {
        let params = [
            ("name", query.as_str().to_owned()),
            ("count", "8".into()),
            ("language", language.to_owned()),
            ("format", "json".into()),
        ];
        let body = self.get(SEARCH_URL, &params).await?;
        Ok(parse::<SearchJson>(&body)?.into_places())
    }
}
