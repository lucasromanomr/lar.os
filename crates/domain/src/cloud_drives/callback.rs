use super::url_codec::{encode, parse_query};
use crate::DomainError;

/// Address `rclone authorize` listens on for the end of the sign-in. Google
/// sends the browser there after the user allows access; on the user's own
/// device nothing answers, so the user copies that address back into Lar,
/// which delivers it to rclone on the server.
const LOOPBACK: [&str; 2] = ["127.0.0.1:53682", "localhost:53682"];
/// Start of the link rclone prints for the user to open.
const LINK_PREFIX: &str = "http://127.0.0.1:53682/auth?state=";
const MAX_STATE: usize = 128;
const MAX_CODE: usize = 1024;

/// The `state` of the sign-in link `rclone authorize` printed in `line`
/// (`... please go to the following link: http://127.0.0.1:53682/auth?state=XYZ`).
/// Only letters, digits, `-` and `_` are accepted, so the state can be put
/// back into a URL as it is.
pub fn authorize_link_state(line: &str) -> Option<String> {
    let start = line.find(LINK_PREFIX)? + LINK_PREFIX.len();
    let state: String = line[start..].chars().take_while(|c| !c.is_whitespace()).collect();
    let valid = !state.is_empty()
        && state.len() <= MAX_STATE
        && state
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_'));
    valid.then_some(state)
}

/// What Google handed back at the end of the sign-in, read from the address
/// the user copied from their browser
/// (`http://127.0.0.1:53682/?state=...&code=...&scope=...`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AuthCallback {
    state: String,
    code: String,
    scope: Option<String>,
}

impl AuthCallback {
    /// Validates the pasted address against the sign-in Lar started:
    /// - when it has a scheme it must be `http://127.0.0.1:53682/` (or
    ///   `localhost`), so it can never steer Lar to another address;
    /// - `state` must be the one of the pending sign-in (a stale or foreign
    ///   address is refused);
    /// - an `error` (the user pressed "Cancel") is reported as such;
    /// - `code` must be present, printable ASCII without spaces.
    pub fn parse(pasted: &str, expected_state: &str) -> Result<Self, DomainError> {
        let invalid = |why: &str| Err(DomainError::Invalid(why.to_owned()));
        let text = pasted.trim();
        let query = if let Some(rest) = text.strip_prefix("http://") {
            let (authority, path) = rest.split_at(rest.find(['/', '?']).unwrap_or(rest.len()));
            if !LOOPBACK.contains(&authority) {
                return invalid("the address must start with http://127.0.0.1:53682/");
            }
            match path.strip_prefix('/').unwrap_or(path).strip_prefix('?') {
                Some(q) => q,
                None => return invalid("the address has no sign-in answer; copy the whole address"),
            }
        } else if text.contains("://") {
            return invalid("the address must start with http://127.0.0.1:53682/");
        } else {
            text.strip_prefix('?').unwrap_or(text)
        };
        let query = query.split('#').next().unwrap_or_default();
        let Some(pairs) = parse_query(query) else {
            return invalid("the address is not valid");
        };
        let get = |key: &str| pairs.iter().find(|(k, _)| k == key).map(|(_, v)| v.as_str());
        if let Some(error) = get("error") {
            let error: String = error.chars().filter(char::is_ascii_graphic).take(64).collect();
            return Err(DomainError::Invalid(format!(
                "Google refused access ({error}); start again"
            )));
        }
        if get("state") != Some(expected_state) {
            return invalid("this address belongs to another sign-in; start again");
        }
        let code = get("code").unwrap_or_default();
        if code.is_empty() || code.len() > MAX_CODE || !code.chars().all(|c| c.is_ascii_graphic()) {
            return invalid("the address has no valid sign-in code; copy the whole address");
        }
        let scope = get("scope")
            .filter(|s| s.len() <= MAX_CODE && s.chars().all(|c| c == ' ' || c.is_ascii_graphic()))
            .map(str::to_owned);
        Ok(Self {
            state: expected_state.to_owned(),
            code: code.to_owned(),
            scope,
        })
    }

    /// The query string to deliver to `rclone authorize`, rebuilt from the
    /// validated values only (never the pasted text).
    pub fn query(&self) -> String {
        let mut q = format!("state={}&code={}", encode(&self.state), encode(&self.code));
        if let Some(scope) = &self.scope {
            q.push_str("&scope=");
            q.push_str(&encode(scope));
        }
        q
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const URL: &str =
        "http://127.0.0.1:53682/?state=Ab-9_x&code=4/0AeaY%2Bz&scope=https://www.googleapis.com/auth/drive";

    #[test]
    fn finds_the_state_in_rclone_output() {
        let line =
            "2026/12/10 NOTICE: Please go to the following link: http://127.0.0.1:53682/auth?state=Ab-9_x\n";
        assert_eq!(authorize_link_state(line).as_deref(), Some("Ab-9_x"));
        assert_eq!(authorize_link_state("Log in and authorize rclone"), None);
        assert_eq!(
            authorize_link_state("http://127.0.0.1:53682/auth?state=a%22b"),
            None
        );
    }

    #[test]
    fn reads_the_copied_address() {
        let cb = AuthCallback::parse(&format!("  {URL}  "), "Ab-9_x").unwrap();
        assert_eq!(cb.code, "4/0AeaY+z");
        assert_eq!(
            cb.query(),
            "state=Ab-9_x&code=4%2F0AeaY%2Bz&scope=https%3A%2F%2Fwww.googleapis.com%2Fauth%2Fdrive"
        );
        // The bare query and localhost are fine too.
        assert!(AuthCallback::parse("state=Ab-9_x&code=c", "Ab-9_x").is_ok());
        assert!(AuthCallback::parse("http://localhost:53682/?state=Ab-9_x&code=c#x", "Ab-9_x").is_ok());
    }

    #[test]
    fn refuses_other_hosts_states_and_cancellations() {
        for bad in [
            "http://evil.example:53682/?state=Ab-9_x&code=c",
            "http://127.0.0.1:80/?state=Ab-9_x&code=c",
            "https://127.0.0.1:53682/?state=Ab-9_x&code=c",
            "http://127.0.0.1:53682@evil/?state=Ab-9_x&code=c",
            "http://127.0.0.1:53682/?state=other&code=c",
            "http://127.0.0.1:53682/?state=Ab-9_x",
            "http://127.0.0.1:53682/?state=Ab-9_x&code=a%20b",
            "http://127.0.0.1:53682/",
            "state=Ab-9_x&code=%zz",
        ] {
            assert!(AuthCallback::parse(bad, "Ab-9_x").is_err(), "{bad}");
        }
        let e = AuthCallback::parse(
            "http://127.0.0.1:53682/?error=access_denied&state=Ab-9_x",
            "Ab-9_x",
        )
        .unwrap_err();
        assert!(e.to_string().contains("access_denied"));
    }
}
