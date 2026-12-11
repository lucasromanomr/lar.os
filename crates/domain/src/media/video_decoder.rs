/// What reads (decodes) the source video before it is converted.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum VideoDecoder {
    /// The CPU, always available and used for anything the hardware cannot read.
    Software,
    /// NVIDIA GPUs through CUDA/NVDEC (`/dev/nvidia0`).
    Cuda,
    /// Intel and AMD GPUs through VA-API (`/dev/dri/renderD128`).
    Vaapi,
    /// The Raspberry Pi 5's HEVC block through DRM (`rpi-hevc-dec`), with Raspberry Pi's ffmpeg.
    Drm,
}

impl VideoDecoder {
    /// Stable name shown to the user and in logs.
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Software => "software",
            Self::Cuda => "cuda",
            Self::Vaapi => "vaapi",
            Self::Drm => "drm",
        }
    }

    /// Whether decoding runs on dedicated hardware instead of the CPU.
    pub fn is_hardware(self) -> bool {
        self != Self::Software
    }
}

/// What a conversion runs on: the decoder of the source and the encoder of the H.264 output,
/// picked separately because some machines (a Raspberry Pi 5) can decode in hardware but not
/// encode.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Acceleration {
    /// What reads the source video.
    pub decoder: VideoDecoder,
    /// What writes the H.264 stream.
    pub encoder: super::VideoEncoder,
}

impl Acceleration {
    /// Everything on the CPU.
    pub const SOFTWARE: Self = Self {
        decoder: VideoDecoder::Software,
        encoder: super::VideoEncoder::Software,
    };
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_the_cpu_is_software() {
        assert!(!VideoDecoder::Software.is_hardware());
        assert!(VideoDecoder::Drm.is_hardware());
        assert_eq!(VideoDecoder::Cuda.as_str(), "cuda");
        assert!(!Acceleration::SOFTWARE.encoder.is_hardware());
    }
}
