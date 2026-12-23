//! Assign a custom name to one installed app.

use axum::{
    Json,
    extract::{Path, State, rejection::JsonRejection},
    http::StatusCode,
};
use lar_domain::{apps::AppId, cloudflare::AppAddressChange};
use serde::Deserialize;
use ts_rs::TS;

use super::AppAddressesState;
use crate::error::ApiError;

/// Body for setting or previewing a custom app name.
#[derive(Debug, Deserialize, TS)]
#[ts(export)]
pub struct AppAddressLabelBody {
    /// The custom label to validate and normalize.
    pub label: String,
}

pub(super) async fn handle(
    State(state): State<AppAddressesState>,
    Path(id): Path<String>,
    body: Result<Json<AppAddressLabelBody>, JsonRejection>,
) -> Result<StatusCode, ApiError> {
    let Json(body) = body?;
    state
        .edit
        .execute(&AppId::parse(&id)?, AppAddressChange::Label(Some(body.label)))
        .await?;
    Ok(StatusCode::NO_CONTENT)
}
