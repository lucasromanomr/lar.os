//! Keeps the location of a URL while dropping parts that can carry credentials.

use crate::links::LinkUrl;

use super::HIDDEN;

pub(super) fn preview(text: &str, host_only: bool) -> Option<String> {
    let text = text.trim();
    let (scheme, rest) = text.split_once("://")?;
    Some(safe_url(scheme, rest, host_only).unwrap_or_else(|| HIDDEN.to_owned()))
}

fn safe_url(scheme: &str, rest: &str, host_only: bool) -> Option<String> {
    if !scheme.starts_with(|c: char| c.is_ascii_alphabetic())
        || !scheme
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b"+-.".contains(&b))
        || rest.contains(|c: char| c.is_whitespace() || c.is_control() || c == '\\')
    {
        return None;
    }
    let end = rest.find(['/', '?', '#']).unwrap_or(rest.len());
    let (authority, suffix) = rest.split_at(end);
    let host_port = authority.rsplit('@').next()?;
    LinkUrl::parse(&format!("http://{host_port}")).ok()?;
    if host_only {
        let host_end = host_port.find(']').map_or_else(
            || host_port.find(':').unwrap_or(host_port.len()),
            |bracket| bracket + 1,
        );
        return Some(format!("{scheme}://{}", &host_port[..host_end]));
    }
    let path = suffix.split(['?', '#']).next()?;
    Some(format!("{scheme}://{host_port}{path}"))
}
