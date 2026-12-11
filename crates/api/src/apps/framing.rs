//! `GET /api/v1/apps/{id}/framing`: whether the app's page can open inside a window.

use axum::Json;
use axum::extract::{Path, State};
use lar_domain::apps::{AppFraming, AppId};
use serde::Serialize;
use ts_rs::TS;

use super::AppsState;
use crate::error::ApiError;

/// How the UI opens the app's page "in a window".
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum AppFramingDto {
    /// In a LarOS window.
    Allowed,
    /// The page refuses to be framed: in a new tab.
    Blocked,
    /// The app has no web page.
    NoPage,
    /// The page did not answer; the UI tries the window anyway.
    Unreachable,
}

impl From<AppFraming> for AppFramingDto {
    fn from(f: AppFraming) -> Self {
        match f {
            AppFraming::Allowed => Self::Allowed,
            AppFraming::Blocked => Self::Blocked,
            AppFraming::NoPage => Self::NoPage,
            AppFraming::Unreachable => Self::Unreachable,
        }
    }
}

/// Body of `GET /api/v1/apps/{id}/framing`.
#[derive(Debug, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct FramingDto {
    pub framing: AppFramingDto,
}

pub async fn handle(
    State(state): State<AppsState>,
    Path(id): Path<String>,
) -> Result<Json<FramingDto>, ApiError> {
    let id = AppId::parse(&id)?;
    let framing = state.framing.execute(&id).await?.into();
    Ok(Json(FramingDto { framing }))
}
