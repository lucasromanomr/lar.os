use crate::DomainError;

/// Image formats accepted as avatars. Never SVG: it can carry scripts.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AvatarKind {
    Png,
    Jpeg,
    Webp,
}

impl AvatarKind {
    /// The `Content-Type` the image is served with.
    pub fn mime(self) -> &'static str {
        match self {
            Self::Png => "image/png",
            Self::Jpeg => "image/jpeg",
            Self::Webp => "image/webp",
        }
    }

    /// Recognises the format by its first bytes, never by what the client claims.
    fn sniff(bytes: &[u8]) -> Option<Self> {
        if bytes.starts_with(b"\x89PNG\r\n\x1a\n") {
            Some(Self::Png)
        } else if bytes.starts_with(&[0xFF, 0xD8, 0xFF]) {
            Some(Self::Jpeg)
        } else if bytes.len() >= 12 && &bytes[..4] == b"RIFF" && &bytes[8..12] == b"WEBP" {
            Some(Self::Webp)
        } else {
            None
        }
    }
}

/// A profile picture: a small PNG, JPEG or WebP. The web UI shrinks photos before sending.
#[derive(Clone, PartialEq, Eq)]
pub struct Avatar {
    kind: AvatarKind,
    bytes: Vec<u8>,
}

impl Avatar {
    /// Largest accepted image, in bytes.
    pub const MAX_BYTES: usize = 512 * 1024;

    /// Checks size and format.
    pub fn parse(bytes: Vec<u8>) -> Result<Self, DomainError> {
        if bytes.len() > Self::MAX_BYTES {
            return Err(
                DomainError::invalid("account_avatar_too_large", "avatar image is too large")
                    .with("maxKb", Self::MAX_BYTES / 1024),
            );
        }
        let kind = AvatarKind::sniff(&bytes).ok_or_else(|| {
            DomainError::invalid("account_avatar_format", "avatar must be PNG, JPEG or WebP")
        })?;
        Ok(Self { kind, bytes })
    }

    /// The image format.
    pub fn kind(&self) -> AvatarKind {
        self.kind
    }

    /// The image file.
    pub fn bytes(&self) -> &[u8] {
        &self.bytes
    }
}

impl std::fmt::Debug for Avatar {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Avatar")
            .field("kind", &self.kind)
            .field("len", &self.bytes.len())
            .finish()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn recognises_the_three_formats() {
        let png = Avatar::parse(b"\x89PNG\r\n\x1a\nrest".to_vec()).unwrap();
        assert_eq!(png.kind().mime(), "image/png");
        let jpeg = Avatar::parse(vec![0xFF, 0xD8, 0xFF, 0xE0, 1, 2]).unwrap();
        assert_eq!(jpeg.kind(), AvatarKind::Jpeg);
        let webp = Avatar::parse(b"RIFF\0\0\0\0WEBPVP8 ".to_vec()).unwrap();
        assert_eq!(webp.kind(), AvatarKind::Webp);
    }

    #[test]
    fn refuses_svg_and_other_files() {
        for bad in [&b"<svg onload=alert(1)>"[..], b"GIF89a", b""] {
            let err = Avatar::parse(bad.to_vec()).unwrap_err();
            assert_eq!(err.code(), Some("account_avatar_format"));
        }
    }

    #[test]
    fn refuses_big_images() {
        let mut big = b"\x89PNG\r\n\x1a\n".to_vec();
        big.resize(Avatar::MAX_BYTES + 1, 0);
        let err = Avatar::parse(big).unwrap_err();
        assert_eq!(err.code(), Some("account_avatar_too_large"));
    }
}
