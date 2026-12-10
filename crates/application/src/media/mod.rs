//! Media use cases: what the player needs to stream a converted video, and the stream itself.

mod get_video_info;
mod stream_video;

#[cfg(test)]
mod fake;

pub use get_video_info::GetVideoInfo;
pub use stream_video::StreamVideo;
