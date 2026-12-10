//! How an app's web page is reached: plain HTTP or HTTPS, as its catalog
//! entry says. Most apps serve HTTP; a few (Crafty) only answer HTTPS.

use crate::DomainError;

/// The scheme of an app's web page. HTTP unless the catalog says HTTPS.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum WebScheme {
    #[default]
    Http,
    Https,
}

impl WebScheme {
    /// Reads a catalog's `scheme` field: `https` in any case is HTTPS; a
    /// missing or unknown value falls back to HTTP, the catalog's default.
    pub fn from_catalog(value: Option<&str>) -> Self {
        match value.map(str::trim) {
            Some(s) if s.eq_ignore_ascii_case("https") => Self::Https,
            _ => Self::Http,
        }
    }

    /// Reads a stored value; anything but `http` or `https` is refused.
    pub fn parse(value: &str) -> Result<Self, DomainError> {
        match value {
            "http" => Ok(Self::Http),
            "https" => Ok(Self::Https),
            other => Err(DomainError::Invalid(format!("unknown web scheme {other:?}"))),
        }
    }

    /// `http` or `https`, as stored and sent to the UI.
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Http => "http",
            Self::Https => "https",
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn catalog_values_default_to_http() {
        assert_eq!(WebScheme::from_catalog(Some("https")), WebScheme::Https);
        assert_eq!(WebScheme::from_catalog(Some(" HTTPS ")), WebScheme::Https);
        assert_eq!(WebScheme::from_catalog(Some("http")), WebScheme::Http);
        assert_eq!(WebScheme::from_catalog(Some("ftp")), WebScheme::Http);
        assert_eq!(WebScheme::from_catalog(None), WebScheme::Http);
    }

    #[test]
    fn stored_values_round_trip() {
        for s in [WebScheme::Http, WebScheme::Https] {
            assert_eq!(WebScheme::parse(s.as_str()).unwrap(), s);
        }
        assert!(WebScheme::parse("HTTPS").is_err());
    }
}
