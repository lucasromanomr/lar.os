use axum::Json;
use axum::extract::State;
use axum::http::StatusCode;
use serde::Deserialize;
use ts_rs::TS;

use super::NetworkState;
use crate::error::ApiError;

/// Body of `POST /api/v1/network/confirm`.
#[derive(Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct ConfirmChangeDto {
    pub token: String,
}

impl std::fmt::Debug for ConfirmChangeDto {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("ConfirmChangeDto").finish_non_exhaustive()
    }
}

/// `POST /api/v1/network/confirm`: 204 once the change is kept.
pub async fn handle(
    State(state): State<NetworkState>,
    Json(body): Json<ConfirmChangeDto>,
) -> Result<StatusCode, ApiError> {
    let uc = state.confirm;
    // Detached too: a confirmation that reached the server should finish saving.
    tokio::spawn(async move { uc.execute(&body.token).await })
        .await
        .map_err(|e| lar_domain::DomainError::external("network confirm task", e))??;
    Ok(StatusCode::NO_CONTENT)
}
