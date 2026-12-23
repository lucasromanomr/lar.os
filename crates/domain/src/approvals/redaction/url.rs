//! Keeps URL structure visible while marking the parts that can carry credentials.

use crate::links::LinkUrl;

use super::HIDDEN;

pub(super) fn preview(text: &str, webhook: bool) -> Option<String> {
    render(text, webhook, true)
}

pub(super) fn field(text: &str, webhook: bool) -> Option<String> {
    // URL fields can accept hosts outside LinkUrl's rules, such as escaped icon hosts.
    // Their handlers validate that format. Redaction only needs clear component boundaries.
    render(text, webhook, false).or_else(|| relative(text))
}

fn render(text: &str, webhook: bool, strict_host: bool) -> Option<String> {
    let original = text;
    let (scheme, rest) = text.trim().split_once("://")?;
    if !valid_scheme(scheme) || rest.contains(|c: char| c.is_whitespace() || c.is_control() || c == '\\') {
        return None;
    }

    let end = rest.find(['/', '?', '#']).unwrap_or(rest.len());
    let (authority, suffix) = rest.split_at(end);
    let (userinfo, host) = authority
        .rsplit_once('@')
        .map_or(("", authority), |(_, host)| ("[hidden]@", host));
    if host.is_empty() {
        return None;
    }
    if strict_host {
        LinkUrl::parse(&format!("http://{host}")).ok()?;
    }
    if webhook {
        return Some(format!("{scheme}://{host}/{HIDDEN}"));
    }
    if userinfo.is_empty() && !suffix.contains(['?', '#']) {
        return Some(original.to_owned());
    }
    Some(format!("{scheme}://{userinfo}{host}{}", mask_suffix(suffix)))
}

fn valid_scheme(scheme: &str) -> bool {
    scheme.starts_with(|c: char| c.is_ascii_alphabetic())
        && scheme
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b"+-.".contains(&b))
}

/// A server-relative URL has no userinfo, but can still carry credentials in its suffix.
fn relative(text: &str) -> Option<String> {
    (text.starts_with('/') && !text.starts_with("//") && !text.contains(['\\', '\r', '\n']))
        .then(|| mask_suffix(text))
}

/// Detects credential-bearing components even when the URL cannot be parsed for review.
pub(super) fn may_have_credentials(text: &str) -> bool {
    let text = text.trim();
    if let Some(address) = text.strip_prefix("//").or_else(|| {
        text.split_once("://")
            .and_then(|(scheme, address)| valid_scheme(scheme).then_some(address))
    }) {
        let authority = address.split(['/', '?', '#']).next().unwrap_or_default();
        return authority.contains('@') || address.contains(['?', '#']);
    }
    text.split_once(':').is_some_and(|(scheme, address)| {
        matches!(scheme.to_ascii_lowercase().as_str(), "http" | "https") && address.contains(['@', '?', '#'])
    })
}

fn mask_suffix(path: &str) -> String {
    let (before_fragment, fragment) = path.split_once('#').map_or((path, ""), |(s, _)| (s, "#[hidden]"));
    let (path, query) = before_fragment
        .split_once('?')
        .map_or((before_fragment, ""), |(s, _)| (s, "?[hidden]"));
    format!("{path}{query}{fragment}")
}
