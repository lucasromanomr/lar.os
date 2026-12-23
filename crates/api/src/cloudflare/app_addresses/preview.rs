//! Local preview of a typed LarOS name.

use axum::Json;
use axum::extract::rejection::QueryRejection;
use axum::extract::{Query, State};
use axum::http::header;
use axum::response::IntoResponse;
use lar_domain::gateway::Hostname;
use serde::{Deserialize, Serialize};
use ts_rs::TS;

use super::AppAddressesState;
use crate::error::ApiError;

/// Candidate inputs for the app-address preview.
#[derive(Debug, Deserialize, TS)]
#[ts(export)]
pub struct AppAddressPreviewQuery {
    /// The typed LarOS name.
    pub hostname: String,
    /// The zone selected for setup.
    pub zone: String,
}

/// A single example address.
#[derive(Debug, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct AppAddressExampleDto {
    /// The app ID used to generate the address.
    pub app_id: String,
    /// The resulting hostname.
    pub hostname: String,
    /// Whether the example uses a neutral ID instead of an installed app.
    pub sample: bool,
}

/// `GET /api/v1/cloudflare/app-addresses/setup/preview?hostname=...&zone=...`.
pub(super) async fn handle(
    State(state): State<AppAddressesState>,
    query: Result<Query<AppAddressPreviewQuery>, QueryRejection>,
) -> Result<impl IntoResponse, ApiError> {
    let Query(query) = query?;
    let examples = state
        .preview
        .execute(Hostname::parse(&query.hostname)?, Hostname::parse(&query.zone)?)
        .await?;
    let examples: Vec<_> = examples
        .into_iter()
        .map(|example| AppAddressExampleDto {
            app_id: example.app_id,
            hostname: example.hostname.to_string(),
            sample: example.sample,
        })
        .collect();
    Ok(([(header::CACHE_CONTROL, "private, no-store")], Json(examples)))
}
