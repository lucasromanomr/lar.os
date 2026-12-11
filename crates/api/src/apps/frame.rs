//! `POST /api/v1/apps/{id}/frame`: the port that serves the app's page for a LarOS window.

use axum::Json;
use axum::extract::{Path, State};
use lar_domain::apps::{AppId, FrameScheme};
use serde::{Deserialize, Serialize};
use ts_rs::TS;

use super::AppsState;
use crate::error::ApiError;

/// Body of `POST /api/v1/apps/{id}/frame`.
#[derive(Debug, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct FrameRequest {
    /// LarOS's page is on HTTPS, so the frame must be too.
    pub secure: bool,
}

/// Answer of `POST /api/v1/apps/{id}/frame`.
#[derive(Debug, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct FrameDto {
    /// Port on this server that shows the app's page; `null` when the app's own address is used.
    pub port: Option<u16>,
}

pub async fn handle(
    State(state): State<AppsState>,
    Path(id): Path<String>,
    Json(body): Json<FrameRequest>,
) -> Result<Json<FrameDto>, ApiError> {
    let id = AppId::parse(&id)?;
    let scheme = if body.secure {
        FrameScheme::Https
    } else {
        FrameScheme::Http
    };
    let port = state.frame.execute(&id, scheme).await?;
    Ok(Json(FrameDto { port }))
}
