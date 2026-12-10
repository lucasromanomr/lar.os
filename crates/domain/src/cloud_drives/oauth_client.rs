use std::fmt;

use crate::DomainError;

/// A Google OAuth client of the user's own ("Desktop app" type), used
/// instead of rclone's shared one when the user brings it (rclone's shared
/// client has a low request quota shared by every rclone user).
///
/// Both values go to `rclone authorize` as arguments and to the rclone
/// config file, so they are limited to the characters Google uses
/// (letters, digits, `.`, `_`, `-`): nothing that could start an option,
/// break a config line or hide a second value.
#[derive(Clone, PartialEq, Eq)]
pub struct OAuthClient {
    id: String,
    secret: String,
}

const MAX_CHARS: usize = 256;

fn check(field: &str, value: &str) -> Result<(), DomainError> {
    let invalid = |why: &str| Err(DomainError::Invalid(format!("{field} {why}")));
    if value.is_empty() {
        return invalid("must not be empty");
    }
    if value.len() > MAX_CHARS {
        return invalid(&format!("must have at most {MAX_CHARS} characters"));
    }
    if value.starts_with(['-', '.']) {
        return invalid("must not start with '-' or '.'");
    }
    if !value
        .chars()
        .all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '_' | '-'))
    {
        return invalid("may only hold letters, digits, '.', '_' and '-'");
    }
    Ok(())
}

impl OAuthClient {
    /// Validates a client id and secret (surrounding spaces are trimmed).
    pub fn parse(id: &str, secret: &str) -> Result<Self, DomainError> {
        let (id, secret) = (id.trim(), secret.trim());
        check("client id", id)?;
        check("client secret", secret)?;
        Ok(Self {
            id: id.to_owned(),
            secret: secret.to_owned(),
        })
    }

    /// Reads the optional pair of a request: both or neither.
    pub fn from_optional(id: Option<&str>, secret: Option<&str>) -> Result<Option<Self>, DomainError> {
        let blank = |v: Option<&str>| v.is_none_or(|s| s.trim().is_empty());
        match (blank(id), blank(secret)) {
            (true, true) => Ok(None),
            (false, false) => Self::parse(id.unwrap_or_default(), secret.unwrap_or_default()).map(Some),
            _ => Err(DomainError::Invalid(
                "client id and client secret go together".into(),
            )),
        }
    }

    /// The client id (not secret).
    pub fn id(&self) -> &str {
        &self.id
    }

    /// The client secret. Call only where it goes to rclone.
    pub fn expose_secret(&self) -> &str {
        &self.secret
    }
}

impl fmt::Debug for OAuthClient {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("OAuthClient")
            .field("id", &self.id)
            .field("secret", &"[redacted]")
            .finish()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn accepts_google_style_values() {
        let c = OAuthClient::parse(" 123-abc.apps.googleusercontent.com ", "GOCSPX-a_b").unwrap();
        assert_eq!(c.id(), "123-abc.apps.googleusercontent.com");
        assert!(!format!("{c:?}").contains("GOCSPX"));
    }

    #[test]
    fn refuses_injection() {
        for (id, secret) in [
            ("-o", "s"),
            ("a b", "s"),
            ("a\nscope = drive", "s"),
            ("a", "s=x"),
            ("a", "s,t"),
            ("a", ""),
        ] {
            assert!(OAuthClient::parse(id, secret).is_err(), "{id:?} {secret:?}");
        }
    }

    #[test]
    fn both_or_neither() {
        assert_eq!(OAuthClient::from_optional(None, Some(" ")).unwrap(), None);
        assert!(OAuthClient::from_optional(Some("a"), None).is_err());
        assert!(
            OAuthClient::from_optional(Some("a"), Some("b"))
                .unwrap()
                .is_some()
        );
    }
}
