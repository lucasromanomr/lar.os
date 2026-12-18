//! A saved plan's independent Drive destination, progress and retry control.

use super::{BackupsState, dto::rfc3339};
use crate::error::ApiError;
use axum::{
    Json,
    extract::{Path, State},
    http::StatusCode,
};
use lar_domain::backups::PlanId;
use serde::{Deserialize, Serialize};
use ts_rs::TS;

/// The browser selects an existing connection. The repository name is server-owned.
#[derive(Debug, Deserialize, TS)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[ts(export)]
pub struct EnableReplicaDto {
    #[ts(type = "number")]
    drive_id: i64,
    keep_last: u16,
}

/// A disabled plan returns JSON null.
#[derive(Debug, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct BackupReplicaDto {
    #[ts(type = "number")]
    drive_id: i64,
    drive_name: String,
    folder: String,
    keep_last: u16,
    sending: bool,
    sent: u32,
    pending: u32,
    missed: u32,
    last_sent: Option<String>,
    retry_at: Option<String>,
}

pub(super) async fn status(
    State(state): State<BackupsState>,
    Path(plan): Path<i64>,
) -> Result<Json<Option<BackupReplicaDto>>, ApiError> {
    let id = PlanId(plan);
    let info = state.replica.status(id).await?;
    Ok(Json(info.map(|s| BackupReplicaDto {
        drive_id: s.drive,
        drive_name: s.name,
        folder: s.folder.as_str().to_owned(),
        keep_last: s.keep_last,
        sending: state.replica.sending(id),
        sent: s.sent,
        pending: s.pending,
        missed: s.missed,
        last_sent: s.last_sent.map(rfc3339),
        retry_at: s.retry_at.map(rfc3339),
    })))
}

pub(super) async fn enable(
    State(state): State<BackupsState>,
    Path(plan): Path<i64>,
    Json(input): Json<EnableReplicaDto>,
) -> Result<StatusCode, ApiError> {
    state
        .replica
        .enable(PlanId(plan), input.drive_id, input.keep_last)
        .await?;
    Ok(StatusCode::NO_CONTENT)
}

pub(super) async fn disable(
    State(state): State<BackupsState>,
    Path(plan): Path<i64>,
) -> Result<StatusCode, ApiError> {
    state.replica.disable(PlanId(plan)).await?;
    Ok(StatusCode::NO_CONTENT)
}

pub(super) async fn retry(
    State(state): State<BackupsState>,
    Path(plan): Path<i64>,
) -> Result<StatusCode, ApiError> {
    state.replica.retry(PlanId(plan)).await?;
    Ok(StatusCode::ACCEPTED)
}
