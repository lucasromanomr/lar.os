use std::collections::BTreeMap;

use axum::Json;
use axum::extract::State;
use axum::http::StatusCode;
use serde::Deserialize;
use ts_rs::TS;

use super::{AppStatusDto, AppsState};
use crate::error::ApiError;

/// Body of `POST /api/v1/apps/install`. `ports` moves published host ports:
/// `{ "8080": 8081 }` publishes the store's 8080 on 8081 instead.
#[derive(Debug, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct InstallRequest {
    pub app_id: String,
    #[serde(default)]
    #[ts(optional, type = "Record<string, number>")]
    pub ports: BTreeMap<u16, u16>,
}

/// Starts the install and answers 202 with its first status; follow it on
/// `/api/v1/apps/{id}/status/stream`. A busy port answers 409 naming a free one.
pub async fn handle(
    State(state): State<AppsState>,
    Json(req): Json<InstallRequest>,
) -> Result<(StatusCode, Json<AppStatusDto>), ApiError> {
    let record = state.install.execute(&req.app_id, &req.ports).await?;
    Ok((StatusCode::ACCEPTED, Json(record.into())))
}
