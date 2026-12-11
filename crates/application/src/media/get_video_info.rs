use std::sync::Arc;

use lar_domain::DomainError;
use lar_domain::files::RelativePath;
use lar_domain::media::{VideoInfo, VideoTranscoder, is_video};

/// Use case: the length of a video and what would convert it, asked by the player before it
/// falls back to a converted stream.
#[derive(Clone)]
pub struct GetVideoInfo {
    transcoder: Arc<dyn VideoTranscoder>,
}

impl std::fmt::Debug for GetVideoInfo {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("GetVideoInfo").finish_non_exhaustive()
    }
}

impl GetVideoInfo {
    pub fn new(transcoder: Arc<dyn VideoTranscoder>) -> Self {
        Self { transcoder }
    }

    pub async fn execute(&self, path: &RelativePath) -> Result<VideoInfo, DomainError> {
        ensure_video(path)?;
        Ok(VideoInfo {
            duration_seconds: self.transcoder.duration(path).await?,
            acceleration: self.transcoder.acceleration().await,
        })
    }
}

/// Refuses anything that is not a video by name, before any program sees the file.
pub(super) fn ensure_video(path: &RelativePath) -> Result<(), DomainError> {
    if path.name().is_some_and(is_video) {
        Ok(())
    } else {
        Err(DomainError::Invalid("this file is not a video".into()))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::media::fake::FakeTranscoder;

    fn use_case() -> GetVideoInfo {
        GetVideoInfo::new(Arc::new(FakeTranscoder))
    }

    #[tokio::test]
    async fn answers_the_length_and_the_encoder() {
        let info = use_case()
            .execute(&RelativePath::parse("Movies/trip.mkv").unwrap())
            .await
            .unwrap();
        assert_eq!(info.duration_seconds, Some(90.5));
        assert!(info.acceleration.encoder.is_hardware());
    }

    #[tokio::test]
    async fn refuses_files_that_are_not_videos() {
        let err = use_case()
            .execute(&RelativePath::parse("notes.txt").unwrap())
            .await
            .unwrap_err();
        assert!(matches!(err, DomainError::Invalid(_)));
    }
}
