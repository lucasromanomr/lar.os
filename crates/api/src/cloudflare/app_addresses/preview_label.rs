//! Preview a proposed custom app name without saving it.

use axum::{
    Json,
    extract::{Path, State, rejection::JsonRejection},
};
use lar_domain::apps::AppId;
use serde::Serialize;
use ts_rs::TS;

use super::{AppAddressLabelBody, AppAddressesState};
use crate::error::ApiError;

/// The normalized address after local and Cloudflare checks.
#[derive(Debug, Serialize, TS)]
#[ts(export)]
pub struct AppAddressLabelPreviewDto {
    /// The hostname that the custom name would use.
    pub hostname: String,
}

pub(super) async fn handle(
    State(state): State<AppAddressesState>,
    Path(id): Path<String>,
    body: Result<Json<AppAddressLabelBody>, JsonRejection>,
) -> Result<Json<AppAddressLabelPreviewDto>, ApiError> {
    let Json(body) = body?;
    let hostname = state
        .preview_label
        .execute(&AppId::parse(&id)?, body.label)
        .await?;
    Ok(Json(AppAddressLabelPreviewDto {
        hostname: hostname.to_string(),
    }))
}
