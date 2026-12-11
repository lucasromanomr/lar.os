use std::sync::Arc;

use lar_domain::media::{Acceleration, VideoTranscoder};

/// Use case: what video conversions run on (GPU or CPU, for decoding and encoding), shown in
/// Settings > Files.
#[derive(Clone)]
pub struct GetAcceleration {
    transcoder: Arc<dyn VideoTranscoder>,
}

impl std::fmt::Debug for GetAcceleration {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("GetAcceleration").finish_non_exhaustive()
    }
}

impl GetAcceleration {
    pub fn new(transcoder: Arc<dyn VideoTranscoder>) -> Self {
        Self { transcoder }
    }

    /// Detects the hardware on the first call (a short test run of `ffmpeg`), then answers
    /// from memory.
    pub async fn execute(&self) -> Acceleration {
        self.transcoder.acceleration().await
    }
}

#[cfg(test)]
mod tests {
    use lar_domain::media::VideoDecoder;

    use super::*;
    use crate::media::fake::FakeTranscoder;

    #[tokio::test]
    async fn answers_the_transcoder_s_choice() {
        let acc = GetAcceleration::new(Arc::new(FakeTranscoder)).execute().await;
        assert_eq!(acc.decoder, VideoDecoder::Drm);
    }
}
