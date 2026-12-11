//! `POST /api/v1/settings-transfer/export`.

use axum::Json;
use axum::extract::State;
use base64::Engine;
use base64::engine::general_purpose::STANDARD;
use serde::{Deserialize, Serialize};
use ts_rs::TS;

use super::SettingsTransferState;
use crate::error::ApiError;

/// Body: the password chosen for the file.
#[derive(Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct ExportSettingsDto {
    pub password: String,
}

impl std::fmt::Debug for ExportSettingsDto {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("ExportSettingsDto").finish_non_exhaustive()
    }
}

/// The sealed file, in base64 like the import takes it; the browser saves it as a download.
#[derive(Debug, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct ExportedSettingsDto {
    pub file: String,
}

/// Seals the settings with the chosen password.
pub async fn handle(
    State(state): State<SettingsTransferState>,
    Json(body): Json<ExportSettingsDto>,
) -> Result<Json<ExportedSettingsDto>, ApiError> {
    let file = state.export.execute(&body.password).await?;
    Ok(Json(ExportedSettingsDto {
        file: STANDARD.encode(file),
    }))
}
