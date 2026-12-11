use axum::Json;
use axum::extract::{Query, State};
use lar_domain::files::RelativePath;
use lar_domain::media::VideoInfo;
use serde::{Deserialize, Serialize};
use ts_rs::TS;

use super::MediaState;
use super::acceleration::AccelerationDto;
use crate::error::ApiError;

#[derive(Debug, Deserialize)]
pub struct VideoQuery {
    path: String,
}

/// A video's length and what would convert it.
#[derive(Debug, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct VideoInfoDto {
    /// Seconds; `null` when the file does not say.
    pub duration_seconds: Option<f64>,
    /// What the conversion decodes and encodes on.
    pub acceleration: AccelerationDto,
}

impl From<VideoInfo> for VideoInfoDto {
    fn from(info: VideoInfo) -> Self {
        Self {
            duration_seconds: info.duration_seconds,
            acceleration: info.acceleration.into(),
        }
    }
}

/// `GET /api/v1/media/video?path=<file>`: length and acceleration, asked before a converted stream.
pub async fn handle(
    State(state): State<MediaState>,
    Query(q): Query<VideoQuery>,
) -> Result<Json<VideoInfoDto>, ApiError> {
    let path = RelativePath::parse(&q.path)?;
    Ok(Json(state.video_info.execute(&path).await?.into()))
}
