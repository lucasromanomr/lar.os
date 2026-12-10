use axum::Json;
use axum::extract::{Path, State};
use lar_domain::remote_mounts::{RemoteMountPatch, Secret};
use serde::Deserialize;
use ts_rs::TS;

use super::{RemoteMountDto, RemoteMountsState, detached};
use crate::error::ApiError;

/// Body of `PATCH /api/v1/remote-mounts/{id}`; missing fields stay as they
/// are. `username: ""` switches to guest access, `version: ""` back to
/// negotiating. The kind cannot change. Its `Debug` leaves the password out.
#[derive(Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct UpdateRemoteMountRequest {
    #[ts(optional)]
    pub name: Option<String>,
    #[ts(optional)]
    pub host: Option<String>,
    #[ts(optional)]
    pub share: Option<String>,
    #[ts(optional)]
    pub username: Option<String>,
    #[ts(optional)]
    pub password: Option<String>,
    #[ts(optional)]
    pub version: Option<String>,
    #[ts(optional)]
    pub read_only: Option<bool>,
    #[ts(optional)]
    pub auto_mount: Option<bool>,
}

// By hand, so the password is never printed.
impl std::fmt::Debug for UpdateRemoteMountRequest {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("UpdateRemoteMountRequest")
            .field("name", &self.name)
            .field("host", &self.host)
            .field("share", &self.share)
            .finish_non_exhaustive()
    }
}

/// A mounted share is mounted again with the new settings; `409` when it is busy.
pub async fn handle(
    State(state): State<RemoteMountsState>,
    Path(id): Path<i64>,
    Json(req): Json<UpdateRemoteMountRequest>,
) -> Result<Json<RemoteMountDto>, ApiError> {
    let patch = RemoteMountPatch {
        name: req.name,
        host: req.host,
        share: req.share,
        username: req.username,
        password: req.password.as_deref().map(Secret::parse).transpose()?,
        version: req.version,
        read_only: req.read_only,
        auto_mount: req.auto_mount,
    };
    let view = detached(state.tasks.clone(), async move {
        state.update.execute(id, patch).await
    })
    .await?;
    Ok(Json(view.into()))
}
