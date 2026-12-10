use axum::Json;
use axum::extract::{Path, State};
use lar_domain::DomainError;
use lar_domain::files::RelativePath;
use lar_domain::shares::{ShareId, ShareName, SharePatch};
use serde::Deserialize;
use ts_rs::TS;

use super::{ShareDto, SharesState, parse_users, run_detached};
use crate::error::ApiError;

/// Body of `PATCH /api/v1/shares/{id}`; missing fields stay as they are.
#[derive(Debug, Default, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct UpdateShareRequest {
    #[ts(optional)]
    pub name: Option<String>,
    #[ts(optional)]
    pub path: Option<String>,
    #[ts(optional)]
    pub read_only: Option<bool>,
    #[ts(optional)]
    pub guest_access: Option<bool>,
    #[ts(optional)]
    pub users: Option<Vec<String>>,
}

impl TryFrom<UpdateShareRequest> for SharePatch {
    type Error = DomainError;

    fn try_from(req: UpdateShareRequest) -> Result<Self, DomainError> {
        Ok(Self {
            name: req.name.as_deref().map(ShareName::parse).transpose()?,
            path: req.path.as_deref().map(RelativePath::parse).transpose()?,
            read_only: req.read_only,
            guest_access: req.guest_access,
            users: req.users.as_deref().map(parse_users).transpose()?,
        })
    }
}

/// `PATCH /api/v1/shares/{id}`, answering with the share after the change.
pub async fn handle(
    State(state): State<SharesState>,
    Path(id): Path<i64>,
    Json(req): Json<UpdateShareRequest>,
) -> Result<Json<ShareDto>, ApiError> {
    let patch = SharePatch::try_from(req)?;
    let update = state.update;
    let share = run_detached(async move { update.execute(ShareId(id), patch).await }).await?;
    Ok(Json(share.into()))
}
