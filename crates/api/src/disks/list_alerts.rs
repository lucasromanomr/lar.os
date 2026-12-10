use axum::Json;
use axum::extract::State;
use lar_domain::disks::DiskAlert;
use serde::Serialize;
use ts_rs::TS;

use super::{DisksState, HealthStatusDto, rfc3339};
use crate::error::ApiError;

/// One item of `GET /api/v1/disks/alerts`, newest first.
#[derive(Debug, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct DiskAlertDto {
    #[ts(type = "number")]
    pub id: i64,
    pub disk: String,
    pub model: Option<String>,
    pub serial: Option<String>,
    pub previous: HealthStatusDto,
    pub current: HealthStatusDto,
    /// Issue codes at the time of the alert.
    pub issues: Vec<String>,
    /// RFC 3339, UTC.
    pub created_at: String,
    pub dismissed: bool,
}

impl From<DiskAlert> for DiskAlertDto {
    fn from(a: DiskAlert) -> Self {
        Self {
            id: a.id,
            disk: a.disk.to_string(),
            model: a.model,
            serial: a.serial,
            previous: a.previous.into(),
            current: a.current.into(),
            issues: a.issues,
            created_at: rfc3339(a.created_at),
            dismissed: a.dismissed,
        }
    }
}

pub async fn handle(State(state): State<DisksState>) -> Result<Json<Vec<DiskAlertDto>>, ApiError> {
    let alerts = state.list_alerts.execute().await?;
    Ok(Json(alerts.into_iter().map(Into::into).collect()))
}
