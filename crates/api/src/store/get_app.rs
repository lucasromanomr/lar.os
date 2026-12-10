use axum::Json;
use axum::extract::{Path, State};

use super::{StoreAppDetailDto, StoreState};
use crate::error::ApiError;

/// `GET /api/v1/store/apps/{id}`.
pub async fn handle(
    State(state): State<StoreState>,
    Path(id): Path<String>,
) -> Result<Json<StoreAppDetailDto>, ApiError> {
    let app = state.get.execute(&id)?;
    let arch = state.list.arch().to_owned();
    Ok(Json(StoreAppDetailDto::new(app, &arch)))
}
