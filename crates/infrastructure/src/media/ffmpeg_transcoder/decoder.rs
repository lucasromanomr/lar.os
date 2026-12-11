//! Choosing the hardware decoder and the `ffmpeg` input arguments for a conversion. Decoding
//! is picked apart from encoding: a Raspberry Pi 5 decodes HEVC in hardware but has no H.264
//! encoder. Without `-hwaccel_output_format`, ffmpeg copies decoded frames back to memory and
//! falls back to the CPU on its own for any codec the hardware cannot read, so one choice
//! works for every file.

use std::path::{Path, PathBuf};

use lar_domain::media::{Acceleration, VideoDecoder, VideoEncoder};

/// Hardware decoders in order of preference, with their `ffmpeg -hwaccels` name.
const HARDWARE: &[(VideoDecoder, &str)] = &[
    (VideoDecoder::Cuda, "cuda"),
    (VideoDecoder::Vaapi, "vaapi"),
    (VideoDecoder::Drm, "drm"),
];

const VAAPI_DEVICE: &str = "/dev/dri/renderD128";
/// Name the Raspberry Pi HEVC decoder gives its Video4Linux device.
const RPI_HEVC: &str = "rpi-hevc-dec";

/// First hardware decoder that `ffmpeg -hwaccels` lists and whose device exists, else the CPU.
pub(super) fn pick(hwaccels_listing: &str, has_device: impl Fn(VideoDecoder) -> bool) -> VideoDecoder {
    HARDWARE
        .iter()
        .find(|(decoder, name)| hwaccels_listing.lines().any(|l| l.trim() == *name) && has_device(*decoder))
        .map_or(VideoDecoder::Software, |(decoder, _)| *decoder)
}

/// The device file a hardware decoder opens; the Pi's is found by name under `sys`
/// (`/sys/class/video4linux`), since its number changes between kernels.
pub(super) fn device(decoder: VideoDecoder, sys: &Path) -> Option<PathBuf> {
    match decoder {
        VideoDecoder::Software => None,
        VideoDecoder::Cuda => Some(PathBuf::from("/dev/nvidia0")),
        VideoDecoder::Vaapi => Some(PathBuf::from(VAAPI_DEVICE)),
        VideoDecoder::Drm => rpi_hevc_device(sys),
    }
}

fn rpi_hevc_device(sys: &Path) -> Option<PathBuf> {
    std::fs::read_dir(sys).ok()?.flatten().find_map(|entry| {
        let name = std::fs::read_to_string(entry.path().join("name")).ok()?;
        (name.trim() == RPI_HEVC).then(|| Path::new("/dev").join(entry.file_name()))
    })
}

/// Arguments that go before the input: the VA-API device (shared by decoding and encoding)
/// and the hardware decoder.
pub(super) fn input_args(acc: Acceleration) -> Vec<&'static str> {
    let vaapi_encode = acc.encoder == VideoEncoder::Vaapi;
    let mut args = Vec::new();
    if vaapi_encode || acc.decoder == VideoDecoder::Vaapi {
        args.extend(["-init_hw_device", "vaapi=va:/dev/dri/renderD128"]);
    }
    if vaapi_encode {
        args.extend(["-filter_hw_device", "va"]);
    }
    match acc.decoder {
        VideoDecoder::Software => {}
        VideoDecoder::Cuda => args.extend(["-hwaccel", "cuda"]),
        VideoDecoder::Vaapi => args.extend(["-hwaccel", "vaapi", "-hwaccel_device", "va"]),
        VideoDecoder::Drm => args.extend(["-hwaccel", "drm"]),
    }
    args
}

#[cfg(test)]
mod tests {
    use super::*;

    const LISTING: &str = "Hardware acceleration methods:\nvdpau\ncuda\nvaapi\ndrm\n";

    #[test]
    fn a_listed_decoder_needs_its_device() {
        assert_eq!(pick(LISTING, |_| false), VideoDecoder::Software);
        assert_eq!(pick(LISTING, |d| d == VideoDecoder::Drm), VideoDecoder::Drm);
        assert_eq!(pick(LISTING, |_| true), VideoDecoder::Cuda);
        assert_eq!(
            pick("Hardware acceleration methods:\n", |_| true),
            VideoDecoder::Software
        );
    }

    #[test]
    fn finds_the_pi_hevc_device_by_name() {
        let sys = tempfile::tempdir().unwrap();
        for (node, name) in [("video10", "bcm2835-codec-decode"), ("video19", "rpi-hevc-dec\n")] {
            std::fs::create_dir(sys.path().join(node)).unwrap();
            std::fs::write(sys.path().join(node).join("name"), name).unwrap();
        }
        assert_eq!(
            device(VideoDecoder::Drm, sys.path()),
            Some(PathBuf::from("/dev/video19"))
        );
        let empty = tempfile::tempdir().unwrap();
        assert_eq!(device(VideoDecoder::Drm, empty.path()), None);
        assert_eq!(device(VideoDecoder::Software, sys.path()), None);
    }

    #[test]
    fn vaapi_shares_one_device_between_decoding_and_encoding() {
        let both = input_args(Acceleration {
            decoder: VideoDecoder::Vaapi,
            encoder: VideoEncoder::Vaapi,
        });
        assert_eq!(both.iter().filter(|a| **a == "-init_hw_device").count(), 1);
        assert!(both.contains(&"-filter_hw_device") && both.ends_with(&["-hwaccel_device", "va"]));
        let pi = input_args(Acceleration {
            decoder: VideoDecoder::Drm,
            encoder: VideoEncoder::Software,
        });
        assert_eq!(pi, ["-hwaccel", "drm"]);
        assert!(input_args(Acceleration::SOFTWARE).is_empty());
        let nvidia = input_args(Acceleration {
            decoder: VideoDecoder::Cuda,
            encoder: VideoEncoder::Nvenc,
        });
        assert_eq!(nvidia, ["-hwaccel", "cuda"]);
    }
}
