use async_trait::async_trait;

use super::Acceleration;
use crate::DomainError;
use crate::files::{ByteStream, RelativePath, ThumbnailSource};

/// Latest start offset accepted, in seconds (two days); anything later is a client error.
pub const MAX_START_SECONDS: u32 = 2 * 24 * 60 * 60;

/// What the player needs to know before streaming a converted video.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct VideoInfo {
    /// Length in seconds, when the file says it.
    pub duration_seconds: Option<f64>,
    /// What a conversion would run on.
    pub acceleration: Acceleration,
}

/// Whether `name` is a video by its extension (the same list as video thumbnails).
pub fn is_video(name: &str) -> bool {
    ThumbnailSource::from_name(name) == Some(ThumbnailSource::Video)
}

/// Converts videos under the files root to a stream every browser plays (H.264 + AAC in
/// fragmented MP4).
#[async_trait]
pub trait VideoTranscoder: Send + Sync {
    /// The decoder and encoder conversions use on this machine.
    async fn acceleration(&self) -> Acceleration;

    /// The video's length in seconds, `None` when the file does not say.
    async fn duration(&self, path: &RelativePath) -> Result<Option<f64>, DomainError>;

    /// The converted video from `start_seconds` on, produced while it is read; dropping the
    /// stream stops the conversion.
    async fn stream(&self, path: &RelativePath, start_seconds: u32) -> Result<ByteStream, DomainError>;
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn videos_are_known_by_extension() {
        assert!(is_video("Trip.MKV"));
        assert!(!is_video("photo.jpg"));
        assert!(!is_video("main.ts"));
    }
}
