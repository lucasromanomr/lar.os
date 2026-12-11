use std::sync::Arc;

use lar_domain::DomainError;
use lar_domain::weather::{Coordinates, Forecast, WeatherSource};

/// Use case: the weather now, the next hours and days at a point.
#[derive(Clone)]
pub struct GetForecast {
    source: Arc<dyn WeatherSource>,
}

impl std::fmt::Debug for GetForecast {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("GetForecast").finish_non_exhaustive()
    }
}

impl GetForecast {
    pub fn new(source: Arc<dyn WeatherSource>) -> Self {
        Self { source }
    }

    /// Checks the point (see [`Coordinates::new`]) and asks the weather service.
    pub async fn execute(&self, latitude: f64, longitude: f64) -> Result<Forecast, DomainError> {
        self.source.forecast(Coordinates::new(latitude, longitude)?).await
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::weather::fakes::{FakeWeather, forecast};

    #[tokio::test]
    async fn asks_for_the_rounded_point() {
        let source = Arc::new(FakeWeather::default());
        let got = GetForecast::new(source.clone())
            .execute(-23.556, -46.634)
            .await
            .unwrap();
        assert_eq!(got, forecast());
        assert_eq!(*source.asked.lock().unwrap(), ["-23.56,-46.63"]);
    }

    #[tokio::test]
    async fn refuses_a_point_off_the_map() {
        let source = Arc::new(FakeWeather::default());
        let err = GetForecast::new(source.clone())
            .execute(120.0, 0.0)
            .await
            .unwrap_err();
        assert_eq!(err.code(), Some("weather_bad_coordinates"));
        assert!(source.asked.lock().unwrap().is_empty());
    }
}
