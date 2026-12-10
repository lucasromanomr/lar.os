use std::fmt;

use crate::DomainError;

/// The OAuth token rclone keeps for a cloud drive (access token, refresh
/// token, expiry), as one line of compact JSON. Never printed: `Debug`
/// shows `[redacted]`.
///
/// It is written only to the root-only rclone config file; the database and
/// the API never see it.
#[derive(Clone, PartialEq, Eq)]
pub struct OAuthToken(String);

/// Anything longer is not a token (a Google token is about 500 bytes).
const MAX_LEN: usize = 8 * 1024;

impl OAuthToken {
    /// Reads a token from what `rclone authorize` printed, or from what the
    /// user pasted of it: either the bare JSON object or the whole output
    /// with its `Paste the following ... --->` / `<---End paste` lines.
    ///
    /// The object must have a non-empty `access_token` and `refresh_token`
    /// (without the refresh token the drive would stop working after an
    /// hour). It is stored re-serialised as compact JSON, so it is always a
    /// single line and cannot break out of its `token = ` config line.
    pub fn parse(text: &str) -> Result<Self, DomainError> {
        let invalid = |why: &str| Err(DomainError::Invalid(format!("token {why}")));
        if text.len() > MAX_LEN {
            return invalid("is too long");
        }
        let (Some(start), Some(end)) = (text.find('{'), text.rfind('}')) else {
            return invalid("not found: paste the text between '--->' and '<---End paste'");
        };
        if end < start {
            return invalid("is not valid JSON");
        }
        let Ok(serde_json::Value::Object(map)) = serde_json::from_str(&text[start..=end]) else {
            return invalid("is not valid JSON");
        };
        let present = |key: &str| {
            map.get(key)
                .and_then(|v| v.as_str())
                .is_some_and(|s| !s.is_empty())
        };
        if !present("access_token") {
            return invalid("has no access_token");
        }
        if !present("refresh_token") {
            return invalid("has no refresh_token; sign in again");
        }
        match serde_json::to_string(&map) {
            Ok(line) => Ok(Self(line)),
            Err(_) => invalid("is not valid JSON"),
        }
    }

    /// The JSON line. Call only where it is written to the rclone config.
    pub fn expose(&self) -> &str {
        &self.0
    }
}

impl fmt::Debug for OAuthToken {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("[redacted]")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const JSON: &str = r#"{"access_token":"ya29.a0Af","token_type":"Bearer","refresh_token":"1//0g","expiry":"2026-12-10T22:00:00.1+00:00"}"#;

    #[test]
    fn reads_the_whole_rclone_output() {
        let out = format!(
            "2026/12/10 21:00:00 NOTICE: Got code\nPaste the following into your remote machine --->\n{JSON}\n<---End paste\n"
        );
        let t = OAuthToken::parse(&out).unwrap();
        assert_eq!(t.expose(), JSON);
        assert_eq!(format!("{t:?}"), "[redacted]");
    }

    #[test]
    fn output_is_one_compact_line() {
        let pretty = "{\n  \"access_token\": \"a\",\n  \"refresh_token\": \"r\\nx = y\"\n}";
        let t = OAuthToken::parse(pretty).unwrap();
        assert!(!t.expose().contains('\n'));
        assert_eq!(t.expose(), r#"{"access_token":"a","refresh_token":"r\nx = y"}"#);
    }

    #[test]
    fn refuses_what_is_not_a_usable_token() {
        for bad in [
            "",
            "eyJ0b2tlbiI6IngifQ",
            "} {",
            "{not json}",
            "[1]",
            r#"{"access_token":"a"}"#,
            r#"{"access_token":"a","refresh_token":""}"#,
            r#"{"refresh_token":"r"}"#,
            &format!(
                r#"{{"access_token":"{}","refresh_token":"r"}}"#,
                "x".repeat(MAX_LEN)
            ),
        ] {
            assert!(OAuthToken::parse(bad).is_err(), "{bad:?}");
        }
    }
}
