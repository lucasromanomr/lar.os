//! Whether an app's web page may be shown inside a LarOS window (an iframe).
//!
//! A page refuses to be framed with `X-Frame-Options` or the `frame-ancestors`
//! directive of `Content-Security-Policy`. LarOS runs on another port than the
//! app, so for the browser it is another origin: `SAMEORIGIN` and `'self'` refuse
//! it too.

use async_trait::async_trait;

use super::WebScheme;
use crate::DomainError;

/// The headers of an app's page that decide framing; every value of a header
/// repeated in the answer, joined with `, `.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct PageHeaders {
    pub frame_options: Option<String>,
    pub content_security_policy: Option<String>,
}

/// What the UI does with "open in a window".
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AppFraming {
    /// The page lets other sites frame it.
    Allowed,
    /// The page refuses to be framed: open it in a new tab.
    Blocked,
    /// The app has no web page.
    NoPage,
    /// The page did not answer (the app is stopped or still starting).
    Unreachable,
}

impl AppFraming {
    /// Reads the headers the way browsers do: `frame-ancestors`, when present,
    /// wins over `X-Frame-Options`.
    pub fn from_headers(headers: &PageHeaders) -> Self {
        if let Some(sources) = headers
            .content_security_policy
            .as_deref()
            .and_then(frame_ancestors)
        {
            return if sources_allow_others(&sources) {
                Self::Allowed
            } else {
                Self::Blocked
            };
        }
        let refuses = headers.frame_options.as_deref().is_some_and(|value| {
            value
                .split(',')
                .map(str::trim)
                .any(|v| v.eq_ignore_ascii_case("deny") || v.eq_ignore_ascii_case("sameorigin"))
        });
        if refuses { Self::Blocked } else { Self::Allowed }
    }
}

/// The source list of the first `frame-ancestors` directive, lower-cased.
fn frame_ancestors(policy: &str) -> Option<Vec<String>> {
    policy.split([',', ';']).find_map(|directive| {
        let mut words = directive.split_whitespace();
        let name = words.next()?;
        name.eq_ignore_ascii_case("frame-ancestors")
            .then(|| words.map(str::to_ascii_lowercase).collect())
    })
}

// shortcut: a list naming other hosts counts as allowed even when LarOS is not among them;
// the window then shows the browser's refusal and keeps its "open in a new tab" button.
fn sources_allow_others(sources: &[String]) -> bool {
    sources.iter().any(|s| s != "'none'" && s != "'self'")
}

/// Reads the framing headers of an app's page, from the server itself.
#[async_trait]
pub trait AppPageProbe: Send + Sync {
    /// Requests `path` on the app's `port` and returns the headers of the answer.
    async fn headers(&self, scheme: WebScheme, port: u16, path: &str) -> Result<PageHeaders, DomainError>;
}

#[cfg(test)]
mod tests {
    use super::*;

    fn framing(frame_options: Option<&str>, csp: Option<&str>) -> AppFraming {
        AppFraming::from_headers(&PageHeaders {
            frame_options: frame_options.map(Into::into),
            content_security_policy: csp.map(Into::into),
        })
    }

    #[test]
    fn no_headers_allow_framing() {
        assert_eq!(framing(None, None), AppFraming::Allowed);
        assert_eq!(framing(None, Some("default-src 'self'")), AppFraming::Allowed);
    }

    #[test]
    fn frame_options_deny_and_sameorigin_refuse() {
        assert_eq!(framing(Some("DENY"), None), AppFraming::Blocked);
        assert_eq!(framing(Some(" sameorigin "), None), AppFraming::Blocked);
        assert_eq!(framing(Some("ALLOW-FROM https://x"), None), AppFraming::Allowed);
    }

    #[test]
    fn frame_ancestors_wins_over_frame_options() {
        assert_eq!(
            framing(Some("DENY"), Some("frame-ancestors *")),
            AppFraming::Allowed
        );
        assert_eq!(
            framing(None, Some("default-src 'self'; Frame-Ancestors 'self'")),
            AppFraming::Blocked
        );
        assert_eq!(framing(None, Some("frame-ancestors 'none'")), AppFraming::Blocked);
        assert_eq!(
            framing(None, Some("frame-ancestors 'self' http://192.168.1.2:*")),
            AppFraming::Allowed
        );
    }
}
