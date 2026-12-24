//! Change the app address default for future installs.

use axum::{
    Json,
    extract::{State, rejection::JsonRejection},
    http::StatusCode,
};
use serde::Deserialize;
use ts_rs::TS;

use super::AppAddressesState;
use crate::error::ApiError;

/// Body of `PUT /api/v1/cloudflare/app-addresses/new-apps`.
#[derive(Debug, Deserialize, TS)]
#[ts(export)]
pub struct AppAddressNewAppsBody {
    /// Whether new installs get an address automatically.
    pub enabled: bool,
}

pub(super) async fn handle(
    State(state): State<AppAddressesState>,
    body: Result<Json<AppAddressNewAppsBody>, JsonRejection>,
) -> Result<StatusCode, ApiError> {
    let Json(body) = body?;
    state.set_auto_new_apps.execute(body.enabled).await?;
    Ok(StatusCode::NO_CONTENT)
}
