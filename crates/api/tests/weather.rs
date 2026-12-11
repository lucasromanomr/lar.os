#![allow(clippy::unwrap_used)] // test helpers: a panic is the failure report

#[allow(dead_code)] // shared with the other tests
mod support {
    pub mod no_session;
}

use std::sync::{Arc, Mutex};
use std::time::{Duration, SystemTime};

use async_trait::async_trait;
use axum::Router;
use axum::body::Body;
use axum::http::{Request, StatusCode};
use http_body_util::BodyExt;
use lar_api::weather::{self, WeatherState};
use lar_application::weather::{GetForecast, SearchPlaces};
use lar_domain::DomainError;
use lar_domain::weather::{
    Coordinates, CurrentWeather, DayForecast, Forecast, HourForecast, Place, PlaceQuery, WeatherCondition,
    WeatherSource,
};
use serde_json::Value;
use support::no_session::without_session;
use tower::ServiceExt;

/// A weather service in memory; `down` makes every call fail as when it can't be reached.
#[derive(Default)]
struct Weather {
    down: bool,
    asked: Mutex<Vec<String>>,
}

fn forecast() -> Forecast {
    Forecast {
        timezone: "America/Sao_Paulo".into(),
        current: CurrentWeather {
            temperature_c: 24.5,
            feels_like_c: 26.0,
            humidity_percent: 70,
            wind_kmh: 9.0,
            condition: WeatherCondition::PartlyCloudy,
            is_day: true,
        },
        hours: vec![HourForecast {
            at: SystemTime::UNIX_EPOCH + Duration::from_secs(1_765_000_800),
            temperature_c: 23.0,
            condition: WeatherCondition::Rain,
            is_day: false,
        }],
        days: vec![DayForecast {
            date: "2025-12-06".into(),
            min_c: 18.0,
            max_c: 29.0,
            condition: WeatherCondition::Thunderstorm,
            precipitation_percent: Some(80),
        }],
    }
}

fn unreachable() -> DomainError {
    DomainError::unavailable_rule("weather_unavailable", "down")
}

#[async_trait]
impl WeatherSource for Weather {
    async fn forecast(&self, at: Coordinates) -> Result<Forecast, DomainError> {
        let asked = format!("{},{}", at.latitude(), at.longitude());
        self.asked.lock().unwrap().push(asked);
        if self.down {
            return Err(unreachable());
        }
        Ok(forecast())
    }

    async fn search(&self, query: &PlaceQuery, language: &str) -> Result<Vec<Place>, DomainError> {
        let asked = format!("{}:{language}", query.as_str());
        self.asked.lock().unwrap().push(asked);
        if self.down {
            return Err(unreachable());
        }
        Ok(vec![Place {
            name: "Campinas".into(),
            region: Some("São Paulo".into()),
            country: Some("Brasil".into()),
            coordinates: Coordinates::new(-22.9056, -47.0608).unwrap(),
        }])
    }
}

fn app(source: Arc<Weather>) -> Router {
    let state = WeatherState {
        forecast: GetForecast::new(source.clone()),
        places: SearchPlaces::new(source),
    };
    Router::new().nest("/api/v1/weather", weather::routes(state))
}

async fn get(router: Router, uri: &str) -> (StatusCode, Value) {
    let response = router
        .oneshot(Request::get(uri).body(Body::empty()).unwrap())
        .await
        .unwrap();
    let status = response.status();
    let bytes = response.into_body().collect().await.unwrap().to_bytes();
    (status, serde_json::from_slice(&bytes).unwrap_or(Value::Null))
}

#[tokio::test]
async fn forecast_comes_in_the_wire_format_for_rounded_coordinates() {
    let source = Arc::new(Weather::default());
    let (status, body) = get(
        app(source.clone()),
        "/api/v1/weather/forecast?latitude=-22.90561&longitude=-47.06083",
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(body["current"]["condition"], "partlyCloudy");
    assert_eq!(body["current"]["humidityPercent"], 70);
    assert_eq!(body["hours"][0]["at"], "2025-12-06T06:00:00Z");
    assert_eq!(body["hours"][0]["isDay"], false);
    assert_eq!(body["days"][0]["precipitationPercent"], 80);
    assert_eq!(body["days"][0]["condition"], "thunderstorm");
    assert_eq!(*source.asked.lock().unwrap(), ["-22.91,-47.06"]);
}

#[tokio::test]
async fn coordinates_off_the_globe_are_refused() {
    let source = Arc::new(Weather::default());
    let (status, body) = get(
        app(source.clone()),
        "/api/v1/weather/forecast?latitude=91&longitude=0",
    )
    .await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
    assert_eq!(body["code"], "weather_bad_coordinates");
    assert!(source.asked.lock().unwrap().is_empty());
}

#[tokio::test]
async fn an_unreachable_service_answers_503_with_its_code() {
    let source = Arc::new(Weather {
        down: true,
        ..Weather::default()
    });
    let (status, body) = get(app(source), "/api/v1/weather/forecast?latitude=0&longitude=0").await;
    assert_eq!(status, StatusCode::SERVICE_UNAVAILABLE);
    assert_eq!(body["code"], "weather_unavailable");
}

#[tokio::test]
async fn places_are_searched_in_the_interface_language() {
    let source = Arc::new(Weather::default());
    let (status, body) = get(
        app(source.clone()),
        "/api/v1/weather/places?q=Campinas&lang=pt-BR",
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(body[0]["name"], "Campinas");
    assert_eq!(body[0]["country"], "Brasil");
    assert_eq!(body[0]["latitude"], -22.91);
    assert_eq!(*source.asked.lock().unwrap(), ["Campinas:pt"]);
}

#[tokio::test]
async fn a_one_letter_search_is_refused() {
    let source = Arc::new(Weather::default());
    let (status, body) = get(app(source), "/api/v1/weather/places?q=a").await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
    assert_eq!(body["code"], "weather_bad_query");
}

#[tokio::test]
async fn weather_needs_a_session() {
    let source = Arc::new(Weather::default());
    let (status, _) = get(
        without_session(app(source)),
        "/api/v1/weather/forecast?latitude=0&longitude=0",
    )
    .await;
    assert_eq!(status, StatusCode::UNAUTHORIZED);
}
