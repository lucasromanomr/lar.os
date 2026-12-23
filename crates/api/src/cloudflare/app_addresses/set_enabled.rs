//! Turn one installed app's address on or off.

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

/// Body for turning a single app address on or off.
#[derive(Debug, Deserialize, TS)]
#[ts(export)]
pub struct AppAddressEnabledBody {
    /// Whether the app's wildcard address should be served.
    pub enabled: bool,
}

pub(super) async fn handle(
    State(state): State<AppAddressesState>,
    Path(id): Path<String>,
    body: Result<Json<AppAddressEnabledBody>, JsonRejection>,
) -> Result<StatusCode, ApiError> {
    let Json(body) = body?;
    state
        .edit
        .execute(&AppId::parse(&id)?, AppAddressChange::Enabled(body.enabled))
        .await?;
    Ok(StatusCode::NO_CONTENT)
}
