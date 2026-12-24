use axum::extract::State;
use axum::http::StatusCode;
use axum::{Extension, Json};
use lar_domain::auth::User;
use lar_domain::factory_reset::OldState;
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
    /// Also erase the old state and earlier factory reset backups, instead of keeping them.
    #[serde(default)]
    #[ts(optional, as = "Option<bool>")]
    pub erase_backup: bool,
}

impl std::fmt::Debug for FactoryResetInputDto {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("FactoryResetInputDto")
            .field("erase_backup", &self.erase_backup)
            .finish_non_exhaustive()
    }
}

/// Answer of a started reset.
#[derive(Debug, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct FactoryResetDto {
    /// Folder under the data folder's `backups/` that keeps the old state; none when it is erased.
    pub backup: Option<String>,
}

/// `POST /api/v1/factory-reset`: `202` once the reset is staged; the apps stop
/// and the server restarts a moment later, in a task of its own, so a client
/// that disconnects cannot stop it halfway.
pub async fn handle(
    State(state): State<FactoryResetState>,
    Extension(user): Extension<User>,
    Json(body): Json<FactoryResetInputDto>,
) -> Result<(StatusCode, Json<FactoryResetDto>), ApiError> {
    let old = if body.erase_backup {
        OldState::Erase
    } else {
        OldState::Keep
    };
    let pending = state.reset.execute(&user, &body.password, old).await?;
    let backup = pending.backup().map(ToString::to_string);
    let delay = state.run_delay;
    tokio::spawn(async move {
        tokio::time::sleep(delay).await;
        pending.run().await;
    });
    Ok((StatusCode::ACCEPTED, Json(FactoryResetDto { backup })))
}
