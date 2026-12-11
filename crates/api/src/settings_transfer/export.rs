//! `POST /api/v1/settings-transfer/export`.

use axum::Json;
use axum::extract::State;
use axum::http::header;
use axum::response::IntoResponse;
use serde::Deserialize;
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

/// The sealed settings file, as a download.
pub async fn handle(
    State(state): State<SettingsTransferState>,
    Json(body): Json<ExportSettingsDto>,
) -> Result<impl IntoResponse, ApiError> {
    let file = state.export.execute(&body.password).await?;
    Ok((
        [
            (header::CONTENT_TYPE, "application/octet-stream"),
            (header::CONTENT_DISPOSITION, "attachment; filename=\"laros-settings.larsettings\""),
            (header::CACHE_CONTROL, "no-store"),
        ],
        file,
    ))
}
