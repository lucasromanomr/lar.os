//! Media routes: converting videos the browser cannot play as they are.

mod acceleration;
mod video_info;
mod video_stream;

use axum::Router;
use axum::routing::get;
use lar_application::media::{GetAcceleration, GetVideoInfo, StreamVideo};

pub use acceleration::AccelerationDto;
pub use video_info::VideoInfoDto;

/// Use cases of the media feature.
#[derive(Debug, Clone)]
pub struct MediaState {
    pub acceleration: GetAcceleration,
    pub video_info: GetVideoInfo,
    pub stream_video: StreamVideo,
}

/// Routes under `/api/v1/media`.
pub fn routes(state: MediaState) -> Router {
    Router::new()
        .route("/acceleration", get(acceleration::handle))
        .route("/video", get(video_info::handle))
        .route("/video/stream", get(video_stream::handle))
        .with_state(state)
}
