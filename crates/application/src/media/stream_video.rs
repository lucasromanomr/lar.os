use std::sync::Arc;

use lar_domain::DomainError;
use lar_domain::files::{ByteStream, RelativePath};
use lar_domain::media::{MAX_START_SECONDS, VideoTranscoder};

use super::get_video_info::ensure_video;

/// Use case: a video converted for the browser, from a given second on (seeking restarts the
/// stream at the new offset).
#[derive(Clone)]
pub struct StreamVideo {
    transcoder: Arc<dyn VideoTranscoder>,
}

impl std::fmt::Debug for StreamVideo {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("StreamVideo").finish_non_exhaustive()
    }
}

impl StreamVideo {
    pub fn new(transcoder: Arc<dyn VideoTranscoder>) -> Self {
        Self { transcoder }
    }

    pub async fn execute(&self, path: &RelativePath, start_seconds: u32) -> Result<ByteStream, DomainError> {
        ensure_video(path)?;
        if start_seconds > MAX_START_SECONDS {
            return Err(DomainError::Invalid("the start is past any video's end".into()));
        }
        self.transcoder.stream(path, start_seconds).await
    }
}

#[cfg(test)]
mod tests {
    use futures_util::StreamExt;

    use super::*;
    use crate::media::fake::FakeTranscoder;

    fn use_case() -> StreamVideo {
        StreamVideo::new(Arc::new(FakeTranscoder))
    }

    #[tokio::test]
    async fn streams_from_the_offset() {
        let mut stream = use_case()
            .execute(&RelativePath::parse("a/b.avi").unwrap(), 42)
            .await
            .unwrap();
        let chunk = stream.next().await.unwrap().unwrap();
        assert_eq!(&chunk[..], b"a/b.avi@42");
    }

    #[tokio::test]
    async fn refuses_other_files_and_absurd_offsets() {
        let not_video = use_case()
            .execute(&RelativePath::parse("a.pdf").unwrap(), 0)
            .await;
        assert!(matches!(not_video, Err(DomainError::Invalid(_))));
        let too_late = use_case()
            .execute(&RelativePath::parse("a.mp4").unwrap(), MAX_START_SECONDS + 1)
            .await;
        assert!(matches!(too_late, Err(DomainError::Invalid(_))));
    }
}
