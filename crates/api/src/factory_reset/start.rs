use axum::extract::State;
use axum::http::StatusCode;
use axum::{Extension, Json};
use lar_domain::auth::User;
use serde::{Deserialize, Serialize};
use ts_rs::TS;

use super::FactoryResetState;
use crate::error::ApiError;

/// Body of `POST /api/v1/factory-reset`.
#[derive(Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct FactoryResetInputDto {
    /// The signed-in user's password, asked again before erasing everything.
    pub password: String,
}

impl std::fmt::Debug for FactoryResetInputDto {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("FactoryResetInputDto { password: *** }")
    }
}

/// Answer of a started reset.
#[derive(Debug, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct FactoryResetDto {
    /// Folder under the data folder's `backups/` that keeps the old state.
    pub backup: String,
}

/// `POST /api/v1/factory-reset`: `202` once the reset is staged; the apps stop
/// and the server restarts a moment later, in a task of its own, so a client
/// that disconnects cannot stop it halfway.
pub async fn handle(
    State(state): State<FactoryResetState>,
    Extension(user): Extension<User>,
    Json(body): Json<FactoryResetInputDto>,
) -> Result<(StatusCode, Json<FactoryResetDto>), ApiError> {
    let pending = state.reset.execute(&user, &body.password).await?;
    let backup = pending.backup().to_string();
    let delay = state.run_delay;
    tokio::spawn(async move {
        tokio::time::sleep(delay).await;
        pending.run().await;
    });
    Ok((StatusCode::ACCEPTED, Json(FactoryResetDto { backup })))
}
