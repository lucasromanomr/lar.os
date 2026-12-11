use async_trait::async_trait;
use lar_domain::DomainError;
use lar_domain::files::{ByteStream, RelativePath};
use lar_domain::media::{Acceleration, VideoDecoder, VideoEncoder, VideoTranscoder};

/// A transcoder that streams its arguments back, so tests can see what reached it.
pub struct FakeTranscoder;

#[async_trait]
impl VideoTranscoder for FakeTranscoder {
    async fn acceleration(&self) -> Acceleration {
        Acceleration {
            decoder: VideoDecoder::Drm,
            encoder: VideoEncoder::Vaapi,
        }
    }

    async fn duration(&self, path: &RelativePath) -> Result<Option<f64>, DomainError> {
        Ok((path.as_str() != "raw.mkv").then_some(90.5))
    }

    async fn stream(&self, path: &RelativePath, start: u32) -> Result<ByteStream, DomainError> {
        let text = format!("{path}@{start}");
        Ok(ByteStream::new(futures_util::stream::iter([Ok(text.into())])))
    }
}
