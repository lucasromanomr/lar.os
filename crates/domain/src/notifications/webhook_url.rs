use std::fmt;

use crate::DomainError;

/// Where a webhook posts: an `http` or `https` URL with a host. Plain `http` is
/// allowed for services on the home network (Home Assistant, a local ntfy).
/// The URL often carries a secret (Discord, Slack), so only [`WebhookUrl::host`]
/// is ever shown back.
#[derive(Clone, PartialEq, Eq)]
pub struct WebhookUrl(String);

impl WebhookUrl {
    pub fn parse(raw: &str) -> Result<Self, DomainError> {
        let s = raw.trim();
        let bad = || DomainError::invalid("webhook_url_invalid", "the webhook address is not an http(s) URL");
        let rest = s
            .strip_prefix("https://")
            .or_else(|| s.strip_prefix("http://"))
            .ok_or_else(bad)?;
        let host = rest.split(['/', '?', '#']).next().unwrap_or("");
        let ok = !host.is_empty()
            && !host.contains('@')
            && s.len() <= 2048
            && !s.chars().any(|c| c.is_whitespace() || c.is_control());
        if ok { Ok(Self(s.to_owned())) } else { Err(bad()) }
    }

    /// The whole URL, for the sender only.
    pub fn expose(&self) -> &str {
        &self.0
    }

    /// Host and port, safe to show.
    pub fn host(&self) -> &str {
        let rest = self.0.split_once("://").map_or("", |(_, r)| r);
        rest.split(['/', '?', '#']).next().unwrap_or("")
    }
}

impl fmt::Debug for WebhookUrl {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "WebhookUrl({}/…)", self.host())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keeps_the_url_and_shows_only_the_host() {
        let u = WebhookUrl::parse("https://discord.com/api/webhooks/1/secret").unwrap();
        assert_eq!(u.host(), "discord.com");
        assert!(!format!("{u:?}").contains("secret"));
        assert_eq!(
            WebhookUrl::parse("http://192.168.1.5:8123/api/webhook/x")
                .unwrap()
                .host(),
            "192.168.1.5:8123"
        );
    }

    #[test]
    fn refuses_other_schemes_and_userinfo() {
        for bad in [
            "",
            "ftp://x",
            "https://",
            "https://user:pw@x.com/",
            "https://x.com/a b",
            "x.com",
        ] {
            assert!(WebhookUrl::parse(bad).is_err(), "{bad}");
        }
    }
}
