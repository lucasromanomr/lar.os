use axum::Json;
use axum::extract::State;
use axum::http::StatusCode;
use lar_domain::remote_mounts::{RemoteMountInput, RemoteMountSpec, Secret};
use serde::Deserialize;
use ts_rs::TS;

use super::{RemoteMountDto, RemoteMountsState, ShareKindDto, detached};
use crate::error::ApiError;

/// Body of `POST /api/v1/remote-mounts`. Its `Debug` leaves the password out.
#[derive(Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct CreateRemoteMountRequest {
    /// Folder name under `Volumes/`.
    pub name: String,
    pub kind: ShareKindDto,
    pub host: String,
    /// SMB share (`Photos`) or NFS export (`/srv/photos`).
    pub share: String,
    /// SMB only; leave out for guest access.
    #[ts(optional)]
    pub username: Option<String>,
    #[ts(optional)]
    pub password: Option<String>,
    /// Protocol version; leave out to negotiate.
    #[ts(optional)]
    pub version: Option<String>,
    #[ts(optional)]
    pub read_only: Option<bool>,
    /// Mount when the LarOS starts; defaults to on.
    #[ts(optional)]
    pub auto_mount: Option<bool>,
}

// By hand, so the password is never printed.
impl std::fmt::Debug for CreateRemoteMountRequest {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("CreateRemoteMountRequest")
            .field("name", &self.name)
            .field("host", &self.host)
            .field("share", &self.share)
            .finish_non_exhaustive()
    }
}

/// Saves and mounts. `201` even when the mount fails: the entry is kept and
/// its `state` says why.
pub async fn handle(
    State(state): State<RemoteMountsState>,
    Json(req): Json<CreateRemoteMountRequest>,
) -> Result<(StatusCode, Json<RemoteMountDto>), ApiError> {
    let spec = RemoteMountSpec::parse(RemoteMountInput {
        name: req.name,
        kind: req.kind.into(),
        host: req.host,
        share: req.share,
        username: req.username,
        password: req.password.as_deref().map(Secret::parse).transpose()?,
        version: req.version,
        read_only: req.read_only.unwrap_or(false),
        auto_mount: req.auto_mount.unwrap_or(true),
    })?;
    let view = detached(
        state.tasks.clone(),
        async move { state.create.execute(spec).await },
    )
    .await?;
    Ok((StatusCode::CREATED, Json(view.into())))
}
