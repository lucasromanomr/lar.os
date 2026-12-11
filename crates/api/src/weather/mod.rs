//! Routes under `/api/v1/weather`: the forecast for the weather widget and the place search
//! used to pick its city. The server asks the weather service, so browsers never call it.

mod dto;
mod forecast;
mod places;

use axum::Router;
use axum::routing::get;
use lar_application::weather::{GetForecast, SearchPlaces};

pub use dto::{CurrentWeatherDto, DayForecastDto, ForecastDto, HourForecastDto, PlaceDto};

/// Use cases of the weather feature.
#[derive(Debug, Clone)]
pub struct WeatherState {
    pub forecast: GetForecast,
    pub places: SearchPlaces,
}

/// Routes under `/api/v1/weather`.
pub fn routes(state: WeatherState) -> Router {
    Router::new()
        .route("/forecast", get(forecast::handle))
        .route("/places", get(places::handle))
        .with_state(state)
}
