use axum::Json;
use axum::extract::{Path, State};
use lar_domain::notifications::{ChannelName, ChannelPatch, Level};
use serde::Deserialize;
use ts_rs::TS;

use super::{ChannelDto, NotificationsState, detached};
use crate::error::ApiError;

/// Body of `PATCH /api/v1/notifications/channels/{id}`: only the fields sent change.
#[derive(Debug, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct ChannelPatchDto {
    #[ts(optional)]
    pub name: Option<String>,
    #[ts(optional)]
    pub min_level: Option<String>,
    #[ts(optional)]
    pub enabled: Option<bool>,
}

/// `PATCH /api/v1/notifications/channels/{id}`.
pub async fn handle(
    State(state): State<NotificationsState>,
    Path(id): Path<i64>,
    Json(dto): Json<ChannelPatchDto>,
) -> Result<Json<ChannelDto>, ApiError> {
    let patch = ChannelPatch {
        name: dto.name.as_deref().map(ChannelName::parse).transpose()?,
        min_level: dto.min_level.as_deref().map(Level::parse).transpose()?,
        enabled: dto.enabled,
    };
    let update = state.update_channel;
    let saved = detached("channel update", async move { update.execute(id, patch).await }).await?;
    Ok(Json(saved.into()))
}
