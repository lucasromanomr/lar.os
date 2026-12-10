use axum::Json;
use axum::extract::{Path, State};
use lar_domain::apps::AppId;
use serde::Serialize;
use ts_rs::TS;

use super::AppJobsState;
use super::dto::JobTicketDto;
use super::settings_dto::{AppSettingsDto, AppSettingsPatch};
use crate::error::ApiError;

/// Answer of a settings change.
#[derive(Debug, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct AppSettingsSaved {
    pub settings: AppSettingsDto,
    /// The `reconfigure` job applying the change; `null` when nothing had to restart.
    pub job: Option<JobTicketDto>,
}

/// `PATCH /api/v1/apps/{id}/settings`: saves the sent fields and, when the
/// containers change, applies them in a job that goes back if the app fails.
pub async fn handle(
    State(state): State<AppJobsState>,
    Path(id): Path<String>,
    Json(patch): Json<AppSettingsPatch>,
) -> Result<Json<AppSettingsSaved>, ApiError> {
    let id = AppId::parse(&id)?;
    let current = state.settings.execute(&id).await?;
    let next = patch.apply(current.settings);
    let job = state.update_settings.execute(&id, next).await?;
    let settings = state.settings.execute(&id).await?.into();
    Ok(Json(AppSettingsSaved {
        settings,
        job: job.map(JobTicketDto::from),
    }))
}
