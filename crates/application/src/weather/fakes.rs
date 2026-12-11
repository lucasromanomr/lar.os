//! A weather service in memory for the use-case tests.
#![allow(clippy::unwrap_used)]

use std::sync::Mutex;

use async_trait::async_trait;
use lar_domain::DomainError;
use lar_domain::weather::{
    Coordinates, CurrentWeather, Forecast, Place, PlaceQuery, WeatherCondition, WeatherSource,
};

/// Answers a fixed forecast and remembers what it was asked.
#[derive(Default)]
pub struct FakeWeather {
    pub asked: Mutex<Vec<String>>,
}

pub fn forecast() -> Forecast {
    Forecast {
        timezone: "America/Sao_Paulo".into(),
        current: CurrentWeather {
            temperature_c: 24.5,
            feels_like_c: 26.0,
            humidity_percent: 70,
            wind_kmh: 9.0,
            condition: WeatherCondition::Clear,
            is_day: true,
        },
        hours: vec![],
        days: vec![],
    }
}

#[async_trait]
impl WeatherSource for FakeWeather {
    async fn forecast(&self, at: Coordinates) -> Result<Forecast, DomainError> {
        self.asked
            .lock()
            .unwrap()
            .push(format!("{},{}", at.latitude(), at.longitude()));
        Ok(forecast())
    }

    async fn search(&self, query: &PlaceQuery, language: &str) -> Result<Vec<Place>, DomainError> {
        self.asked
            .lock()
            .unwrap()
            .push(format!("{}:{language}", query.as_str()));
        Ok(vec![Place {
            name: query.as_str().into(),
            region: None,
            country: Some("Brasil".into()),
            coordinates: Coordinates::new(-22.9, -47.06).unwrap(),
        }])
    }
}
