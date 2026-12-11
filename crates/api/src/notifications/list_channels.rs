use axum::Json;
use axum::extract::State;

use super::{ChannelDto, NotificationsState};
use crate::error::ApiError;

/// `GET /api/v1/notifications/channels`: every channel, oldest first.
pub async fn handle(State(state): State<NotificationsState>) -> Result<Json<Vec<ChannelDto>>, ApiError> {
    let channels = state.list_channels.execute().await?;
    Ok(Json(channels.into_iter().map(Into::into).collect()))
}
