use super::LinkUrl;
use crate::DomainError;

/// What a link tile shows as its picture.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub enum LinkIcon {
    /// The site's own icon, found on the page the link opens (the default).
    #[default]
    Favicon,
    /// A plain coloured tile with a globe, drawn by the interface.
    Glyph,
    /// A picture at another address, such as a logo.
    Image(LinkUrl),
}

impl LinkIcon {
    /// Builds an icon from its stored or submitted kind (`favicon`, `glyph`, `image`) and, for
    /// `image`, the picture's address.
    pub fn parse(kind: &str, image_url: Option<&str>) -> Result<Self, DomainError> {
        match kind {
            "favicon" => Ok(Self::Favicon),
            "glyph" => Ok(Self::Glyph),
            "image" => {
                let url = image_url
                    .ok_or_else(|| DomainError::Invalid("an image icon needs its address".into()))?;
                Ok(Self::Image(LinkUrl::parse(url)?))
            }
            other => Err(DomainError::Invalid(format!("unknown link icon kind {other:?}"))),
        }
    }

    /// The kind as stored and sent: `favicon`, `glyph` or `image`.
    pub fn kind(&self) -> &'static str {
        match self {
            Self::Favicon => "favicon",
            Self::Glyph => "glyph",
            Self::Image(_) => "image",
        }
    }

    /// The picture's address, for an `image` icon.
    pub fn image_url(&self) -> Option<&LinkUrl> {
        match self {
            Self::Image(url) => Some(url),
            _ => None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn kinds_round_trip_and_images_need_a_valid_address() {
        for kind in ["favicon", "glyph"] {
            assert_eq!(LinkIcon::parse(kind, None).map(|i| i.kind()).ok(), Some(kind));
        }
        let image = LinkIcon::parse("image", Some("https://example.com/logo.png")).ok();
        assert_eq!(
            image.as_ref().and_then(LinkIcon::image_url).map(LinkUrl::as_str),
            Some("https://example.com/logo.png")
        );
        assert!(LinkIcon::parse("image", None).is_err());
        assert!(LinkIcon::parse("image", Some("javascript:alert(1)")).is_err());
        assert!(LinkIcon::parse("emoji", None).is_err());
    }
}
