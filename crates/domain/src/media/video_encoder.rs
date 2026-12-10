/// What converts videos to H.264 for the browser.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum VideoEncoder {
    /// The CPU (`libx264`), always available; capped at 720p because it is slow on a Pi.
    Software,
    /// Intel and AMD GPUs through VA-API (`/dev/dri/renderD128`).
    Vaapi,
    /// NVIDIA GPUs through NVENC (`/dev/nvidia0`).
    Nvenc,
    /// The Video4Linux memory-to-memory encoder, such as a Raspberry Pi 4's (`/dev/video11`).
    V4l2m2m,
}

impl VideoEncoder {
    /// Stable name shown to the user and in logs.
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Software => "software",
            Self::Vaapi => "vaapi",
            Self::Nvenc => "nvenc",
            Self::V4l2m2m => "v4l2m2m",
        }
    }

    /// Whether the conversion runs on dedicated hardware instead of the CPU.
    pub fn is_hardware(self) -> bool {
        self != Self::Software
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_the_cpu_is_software() {
        assert!(!VideoEncoder::Software.is_hardware());
        assert!(VideoEncoder::Vaapi.is_hardware());
        assert_eq!(VideoEncoder::Nvenc.as_str(), "nvenc");
    }
}
