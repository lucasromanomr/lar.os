use axum::Json;
use axum::extract::{Query, State};
use serde::Deserialize;

use super::{PlaceDto, WeatherState};
use crate::error::ApiError;

/// Query of `GET /api/v1/weather/places`.
#[derive(Debug, Deserialize)]
pub struct PlacesQuery {
    pub q: String,
    /// The interface language (`pt-BR`, `en`); names come in it where the service knows them.
    #[serde(default)]
    pub lang: String,
}

/// `GET /api/v1/weather/places?q=&lang=`: up to eight places named like `q`, best first.
pub async fn handle(
    State(state): State<WeatherState>,
    Query(q): Query<PlacesQuery>,
) -> Result<Json<Vec<PlaceDto>>, ApiError> {
    let places = state.places.execute(&q.q, &q.lang).await?;
    Ok(Json(places.into_iter().map(Into::into).collect()))
}
