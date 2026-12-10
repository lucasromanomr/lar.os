use std::time::{SystemTime, UNIX_EPOCH};

use axum::Json;
use axum::extract::State;
use lar_domain::docker_space::AutoClean;
use serde::Serialize;
use time::OffsetDateTime;
use time::format_description::well_known::Rfc3339;
use ts_rs::TS;

use super::DockerSpaceState;
use crate::error::ApiError;

/// The weekly cleanup of unused images.
#[derive(Debug, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct AutoCleanDto {
    pub enabled: bool,
    /// RFC 3339, UTC; `null` before the first run.
    pub last_run_at: Option<String>,
}

impl From<AutoClean> for AutoCleanDto {
    fn from(a: AutoClean) -> Self {
        Self {
            enabled: a.enabled,
            last_run_at: a.last_run.map(rfc3339),
        }
    }
}

/// Whole seconds in UTC; times before 1970 clamp to the epoch.
fn rfc3339(t: SystemTime) -> String {
    let secs = t
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| i64::try_from(d.as_secs()).unwrap_or(0));
    OffsetDateTime::from_unix_timestamp(secs)
        .unwrap_or(OffsetDateTime::UNIX_EPOCH)
        .format(&Rfc3339)
        .unwrap_or_else(|_| "1970-01-01T00:00:00Z".to_owned())
}

/// `GET /api/v1/docker/space/auto`.
pub async fn handle(State(state): State<DockerSpaceState>) -> Result<Json<AutoCleanDto>, ApiError> {
    Ok(Json(state.get_auto.execute().await?.into()))
}
