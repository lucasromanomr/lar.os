use axum::Json;
use axum::extract::State;
use axum::http::StatusCode;
use lar_domain::files::RelativePath;
use lar_domain::shares::{ShareName, ShareSpec};
use serde::Deserialize;
use ts_rs::TS;

use super::{ShareDto, SharesState, parse_users, run_detached};
use crate::error::ApiError;

/// Body of `POST /api/v1/shares`.
#[derive(Debug, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct CreateShareRequest {
    pub name: String,
    /// Existing folder, relative to the files root.
    pub path: String,
    /// Default `false`.
    #[ts(optional)]
    pub read_only: Option<bool>,
    /// Default `false`.
    #[ts(optional)]
    pub guest_access: Option<bool>,
    /// Default none (then guest access is required).
    #[ts(optional)]
    pub users: Option<Vec<String>>,
}

/// `POST /api/v1/shares`: 201 with the new share.
pub async fn handle(
    State(state): State<SharesState>,
    Json(req): Json<CreateShareRequest>,
) -> Result<(StatusCode, Json<ShareDto>), ApiError> {
    let spec = ShareSpec::new(
        ShareName::parse(&req.name)?,
        RelativePath::parse(&req.path)?,
        req.read_only.unwrap_or(false),
        req.guest_access.unwrap_or(false),
        parse_users(req.users.as_deref().unwrap_or_default())?,
    )?;
    let create = state.create;
    let share = run_detached(async move { create.execute(spec).await }).await?;
    Ok((StatusCode::CREATED, Json(share.into())))
}
