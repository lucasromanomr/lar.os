use axum::Json;
use axum::extract::{Query, State};
use serde::{Deserialize, Serialize};
use ts_rs::TS;

use super::{NotificationDto, NotificationsState};
use crate::error::ApiError;

#[derive(Debug, Deserialize)]
pub struct ListQuery {
    limit: Option<u32>,
}

/// Answer of `GET /api/v1/notifications`.
#[derive(Debug, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct NotificationPageDto {
    /// Newest first.
    pub items: Vec<NotificationDto>,
    pub unread: u32,
}

/// `GET /api/v1/notifications?limit=50`: the newest notifications (limit 1 to 500, default 50).
pub async fn handle(
    State(state): State<NotificationsState>,
    Query(q): Query<ListQuery>,
) -> Result<Json<NotificationPageDto>, ApiError> {
    let page = state.list.execute(q.limit.unwrap_or(50)).await?;
    Ok(Json(NotificationPageDto {
        items: page.items.into_iter().map(Into::into).collect(),
        unread: page.unread,
    }))
}
