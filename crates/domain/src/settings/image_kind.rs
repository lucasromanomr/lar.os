/// Largest wallpaper accepted: 20 MiB.
pub const MAX_WALLPAPER_BYTES: u64 = 20 * 1024 * 1024;

/// Widest and tallest wallpaper accepted, in pixels: room for an 8K screen
/// and a 48-megapixel phone photo, while decoding stays within a few hundred
/// MB on the Pi.
pub const MAX_WALLPAPER_SIDE: u32 = 8192;

/// Image formats accepted as wallpaper, told apart by their first bytes,
/// never by a name or a header the client sends.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ImageKind {
    Jpeg,
    Png,
    Webp,
}

impl ImageKind {
    /// Bytes `sniff` needs to decide.
    pub const HEAD_LEN: usize = 12;

    pub fn sniff(head: &[u8]) -> Option<Self> {
        if head.starts_with(&[0xFF, 0xD8, 0xFF]) {
            Some(Self::Jpeg)
        } else if head.starts_with(b"\x89PNG\r\n\x1a\n") {
            Some(Self::Png)
        } else if head.len() >= 12 && head.starts_with(b"RIFF") && &head[8..12] == b"WEBP" {
            Some(Self::Webp)
        } else {
            None
        }
    }

    pub fn content_type(self) -> &'static str {
        match self {
            Self::Jpeg => "image/jpeg",
            Self::Png => "image/png",
            Self::Webp => "image/webp",
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn knows_the_three_formats() {
        assert_eq!(
            ImageKind::sniff(&[0xFF, 0xD8, 0xFF, 0xE0, 0, 0]),
            Some(ImageKind::Jpeg)
        );
        assert_eq!(
            ImageKind::sniff(b"\x89PNG\r\n\x1a\n\0\0\0\rIHDR"),
            Some(ImageKind::Png)
        );
        assert_eq!(ImageKind::sniff(b"RIFF\x10\0\0\0WEBPVP8 "), Some(ImageKind::Webp));
        assert_eq!(ImageKind::Webp.content_type(), "image/webp");
    }

    #[test]
    fn refuses_anything_else() {
        for bad in [
            &b""[..],
            b"\xFF\xD8",
            b"GIF89a......",
            b"<svg xmlns=",
            b"RIFF\0\0\0\0WAVEfmt ",
            b"RIFF\0\0\0\0WEB",
            b"\x89PNG\r\n",
        ] {
            assert_eq!(ImageKind::sniff(bad), None, "{bad:?}");
        }
    }
}
