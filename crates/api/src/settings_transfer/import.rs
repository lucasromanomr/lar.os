//! `POST /api/v1/settings-transfer/import`.

use axum::Json;
use axum::extract::State;
use axum::http::StatusCode;
use base64::Engine;
use base64::engine::general_purpose::STANDARD;
use lar_domain::DomainError;
use serde::{Deserialize, Serialize};
use ts_rs::TS;

use super::SettingsTransferState;
use crate::error::ApiError;

/// Body: the file (base64) and its password.
#[derive(Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct ImportSettingsDto {
    pub file: String,
    pub password: String,
}

impl std::fmt::Debug for ImportSettingsDto {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("ImportSettingsDto").finish_non_exhaustive()
    }
}

/// What was taken in; LarOS restarts right after answering.
#[derive(Debug, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct ImportedSettingsDto {
    pub tables: u32,
}

/// Replaces the settings (202), then restarts LarOS. Everyone signs in again afterwards.
pub async fn handle(
    State(state): State<SettingsTransferState>,
    Json(body): Json<ImportSettingsDto>,
) -> Result<(StatusCode, Json<ImportedSettingsDto>), ApiError> {
    let file = STANDARD
        .decode(body.file.trim())
        .map_err(|_| DomainError::invalid("settings_transfer_not_a_file", "the file is not base64"))?;
    let report = state.import.execute(file, &body.password).await?;
    let (import, delay) = (state.import.clone(), state.restart_delay);
    tokio::spawn(async move {
        tokio::time::sleep(delay).await;
        import.restart();
    });
    Ok((
        StatusCode::ACCEPTED,
        Json(ImportedSettingsDto {
            tables: report.tables,
        }),
    ))
}
