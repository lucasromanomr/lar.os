//! Media feature: playing videos that the browser cannot play as they are, by converting them
//! on the server, on the GPU when there is one (decoding and encoding are picked separately).

mod transcoder;
mod video_decoder;
mod video_encoder;

pub use transcoder::{MAX_START_SECONDS, VideoInfo, VideoTranscoder, is_video};
pub use video_decoder::{Acceleration, VideoDecoder};
pub use video_encoder::VideoEncoder;
