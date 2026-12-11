use axum::Json;
use axum::extract::State;
use axum::http::StatusCode;
use serde::Deserialize;
use ts_rs::TS;

use super::StoreState;
use super::list_sources::StoreSourceDto;
use crate::error::ApiError;

/// Body of `POST /api/v1/store/sources`.
#[derive(Debug, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct AddStoreSourceRequest {
    pub name: String,
    /// `https://` address of a CasaOS-layout `.zip` or `.tar.gz`.
    pub url: String,
}

/// `POST /api/v1/store/sources`: downloads and reads the store, then keeps it.
/// 201 with the source; 400 `store_source_unreachable` when it cannot be read.
pub async fn handle(
    State(state): State<StoreState>,
    Json(req): Json<AddStoreSourceRequest>,
) -> Result<(StatusCode, Json<StoreSourceDto>), ApiError> {
    let added = state.add_source.execute(&req.name, &req.url).await?;
    Ok((StatusCode::CREATED, Json((&added).into())))
}
