use axum::Json;
use axum::extract::{Query, State};
use serde::Deserialize;

use super::{ForecastDto, WeatherState};
use crate::error::ApiError;

/// Query of `GET /api/v1/weather/forecast`.
#[derive(Debug, Deserialize)]
pub struct ForecastQuery {
    pub latitude: f64,
    pub longitude: f64,
}

/// `GET /api/v1/weather/forecast?latitude=&longitude=`: now, the next 24 hours and 7 days;
/// `503 weather_unavailable` when the weather service can't be reached.
pub async fn handle(
    State(state): State<WeatherState>,
    Query(q): Query<ForecastQuery>,
) -> Result<Json<ForecastDto>, ApiError> {
    Ok(Json(
        state.forecast.execute(q.latitude, q.longitude).await?.into(),
    ))
}
