use std::fmt;

/// Picture formats a link icon may have; anything else is refused.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ImageType {
    Png,
    Jpeg,
    Gif,
    Webp,
    Ico,
    Svg,
}

impl ImageType {
    /// Tells the format from the first bytes, never from what the remote server claims.
    pub fn sniff(bytes: &[u8]) -> Option<Self> {
        let starts = |magic: &[u8]| bytes.starts_with(magic);
        if starts(b"\x89PNG\r\n\x1a\n") {
            return Some(Self::Png);
        }
        if starts(b"\xff\xd8\xff") {
            return Some(Self::Jpeg);
        }
        if starts(b"GIF87a") || starts(b"GIF89a") {
            return Some(Self::Gif);
        }
        if bytes.len() >= 12 && starts(b"RIFF") && &bytes[8..12] == b"WEBP" {
            return Some(Self::Webp);
        }
        if starts(b"\x00\x00\x01\x00") {
            return Some(Self::Ico);
        }
        looks_like_svg(bytes).then_some(Self::Svg)
    }

    /// The media type sent to the browser.
    pub fn mime(self) -> &'static str {
        match self {
            Self::Png => "image/png",
            Self::Jpeg => "image/jpeg",
            Self::Gif => "image/gif",
            Self::Webp => "image/webp",
            Self::Ico => "image/x-icon",
            Self::Svg => "image/svg+xml",
        }
    }
}

/// An SVG document: text whose first tag (after an optional XML prolog or comments) is `<svg`.
fn looks_like_svg(bytes: &[u8]) -> bool {
    let head = &bytes[..bytes.len().min(1024)];
    let Ok(text) = std::str::from_utf8(head).or_else(|e| std::str::from_utf8(&head[..e.valid_up_to()]))
    else {
        return false;
    };
    let lower = text
        .trim_start_matches('\u{feff}')
        .trim_start()
        .to_ascii_lowercase();
    lower.starts_with("<svg")
        || ((lower.starts_with("<?xml") || lower.starts_with("<!--")) && lower.contains("<svg"))
}

/// A link icon ready to send: its format and bytes (at most [`IconImage::MAX_BYTES`]).
#[derive(Clone, PartialEq, Eq)]
pub struct IconImage {
    pub kind: ImageType,
    pub bytes: Vec<u8>,
}

impl IconImage {
    /// Largest icon accepted, in bytes; favicons are a few KB.
    pub const MAX_BYTES: usize = 256 * 1024;

    /// Checks the bytes: a known picture format within the size limit.
    pub fn from_bytes(bytes: Vec<u8>) -> Option<Self> {
        if bytes.len() > Self::MAX_BYTES {
            return None;
        }
        ImageType::sniff(&bytes).map(|kind| Self { kind, bytes })
    }
}

impl fmt::Debug for IconImage {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("IconImage")
            .field("kind", &self.kind)
            .field("len", &self.bytes.len())
            .finish()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn formats_come_from_the_bytes() {
        assert_eq!(ImageType::sniff(b"\x89PNG\r\n\x1a\nrest"), Some(ImageType::Png));
        assert_eq!(ImageType::sniff(b"\xff\xd8\xff\xe0"), Some(ImageType::Jpeg));
        assert_eq!(ImageType::sniff(b"GIF89a.."), Some(ImageType::Gif));
        assert_eq!(ImageType::sniff(b"RIFF\0\0\0\0WEBPVP8 "), Some(ImageType::Webp));
        assert_eq!(
            ImageType::sniff(b"\x00\x00\x01\x00\x01\x00"),
            Some(ImageType::Ico)
        );
        assert_eq!(
            ImageType::sniff(b"  <svg xmlns='http://www.w3.org/2000/svg'/>"),
            Some(ImageType::Svg)
        );
        assert_eq!(
            ImageType::sniff(b"<?xml version='1.0'?><svg/>"),
            Some(ImageType::Svg)
        );
        assert_eq!(ImageType::sniff(b"<!doctype html><html>"), None);
        assert_eq!(ImageType::sniff(b""), None);
    }

    #[test]
    fn icons_are_pictures_within_the_limit() {
        assert!(IconImage::from_bytes(b"GIF89a".to_vec()).is_some());
        assert!(IconImage::from_bytes(b"hello".to_vec()).is_none());
        let mut big = b"GIF89a".to_vec();
        big.resize(IconImage::MAX_BYTES + 1, 0);
        assert!(IconImage::from_bytes(big).is_none());
    }
}
