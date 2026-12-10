//! The tunnel token Cloudflare gives for running a connector.

use std::fmt;

use base64::Engine;
use base64::engine::general_purpose::{STANDARD, STANDARD_NO_PAD};

use crate::DomainError;

/// A tunnel token: base64 of `{"a": account, "t": tunnel id, "s": secret}`.
/// `Debug` never prints it.
#[derive(Clone, PartialEq, Eq)]
pub struct TunnelToken {
    raw: String,
    account_id: String,
    tunnel_id: String,
}

impl TunnelToken {
    /// Accepts the bare token or a whole command Cloudflare shows
    /// (`cloudflared service install <token>`, `… run --token <token>`,
    /// `docker run … --token <token>`). Errors never repeat the input.
    pub fn parse(pasted: &str) -> Result<Self, DomainError> {
        let invalid = || DomainError::Invalid("not a Cloudflare tunnel token".into());
        let raw = extract(pasted).ok_or_else(invalid)?;
        if raw.len() > 4096 {
            return Err(invalid());
        }
        let bytes = STANDARD
            .decode(raw)
            .or_else(|_| STANDARD_NO_PAD.decode(raw))
            .map_err(|_| invalid())?;
        let json: serde_json::Value = serde_json::from_slice(&bytes).map_err(|_| invalid())?;
        let field = |k: &str| {
            json.get(k)
                .and_then(serde_json::Value::as_str)
                .filter(|v| !v.is_empty())
        };
        let (Some(account_id), Some(tunnel_id), Some(_)) = (field("a"), field("t"), field("s")) else {
            return Err(invalid());
        };
        if !is_uuid(tunnel_id) {
            return Err(invalid());
        }
        if !account_id.bytes().all(|b| b.is_ascii_alphanumeric()) {
            return Err(invalid());
        }
        Ok(Self {
            // cloudflared only reads padded base64: a token pasted without its
            // padding is stored with it put back.
            raw: STANDARD.encode(&bytes),
            account_id: account_id.to_owned(),
            tunnel_id: tunnel_id.to_ascii_lowercase(),
        })
    }

    /// The tunnel's id (a UUID), safe to show.
    pub fn tunnel_id(&self) -> &str {
        &self.tunnel_id
    }

    /// The Cloudflare account the tunnel belongs to.
    pub fn account_id(&self) -> &str {
        &self.account_id
    }

    /// The `CNAME` target public names point at: `<tunnel id>.cfargotunnel.com`.
    pub fn cname_target(&self) -> String {
        format!("{}.cfargotunnel.com", self.tunnel_id)
    }

    /// The token itself, only for handing it to the connector or the store.
    pub fn expose(&self) -> &str {
        &self.raw
    }
}

impl fmt::Debug for TunnelToken {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("TunnelToken")
            .field("tunnel_id", &self.tunnel_id)
            .finish_non_exhaustive()
    }
}

/// The token inside a pasted command: the word after `--token`, else the last word.
fn extract(pasted: &str) -> Option<&str> {
    let words: Vec<&str> = pasted
        .split_whitespace()
        .map(|w| w.trim_matches(|c| c == '"' || c == '\''))
        .filter(|w| !w.is_empty())
        .collect();
    let after_flag = words
        .iter()
        .position(|w| *w == "--token")
        .and_then(|i| words.get(i + 1))
        .copied();
    // `--token="…"` kept its closing quote out but its opening one in.
    let inline = words
        .iter()
        .find_map(|w| w.strip_prefix("--token="))
        .map(|v| v.trim_matches(|c| c == '"' || c == '\''));
    after_flag.or(inline).or_else(|| words.last().copied())
}

fn is_uuid(s: &str) -> bool {
    let groups: Vec<&str> = s.split('-').collect();
    groups.iter().map(|g| g.len()).eq([8, 4, 4, 4, 12])
        && groups.iter().all(|g| g.bytes().all(|b| b.is_ascii_hexdigit()))
}

#[cfg(test)]
mod tests {
    use super::*;

    const ID: &str = "6ff42ae2-765d-4adf-8112-31c55c1551ef";

    fn token() -> String {
        STANDARD.encode(format!(r#"{{"a":"acc0123","t":"{ID}","s":"c2VjcmV0"}}"#))
    }

    #[test]
    fn bare_token_and_pasted_commands() {
        let t = token();
        for pasted in [
            t.clone(),
            format!("  {t}\n"),
            format!("sudo cloudflared service install {t}"),
            format!("cloudflared tunnel --no-autoupdate run --token {t}"),
            format!("docker run cloudflare/cloudflared:latest tunnel --no-autoupdate run --token \"{t}\""),
            format!("cloudflared tunnel run --token={t}"),
            format!("cloudflared tunnel run --token=\"{t}\""),
            format!("cloudflared tunnel run --token='{t}'"),
            t.trim_end_matches('=').to_owned(),
        ] {
            let parsed = TunnelToken::parse(&pasted).unwrap();
            assert_eq!(parsed.tunnel_id(), ID, "{pasted}");
            assert_eq!(parsed.expose(), t);
            assert_eq!(parsed.account_id(), "acc0123");
            assert_eq!(parsed.cname_target(), format!("{ID}.cfargotunnel.com"));
        }
    }

    #[test]
    fn refuses_anything_else_without_echoing_it() {
        let missing_secret = STANDARD.encode(format!(r#"{{"a":"acc","t":"{ID}"}}"#));
        let bad_id = STANDARD.encode(r#"{"a":"acc","t":"not-a-uuid","s":"x"}"#);
        for bad in [
            "",
            "hello",
            "eyJub3QganNvbg",
            missing_secret.as_str(),
            bad_id.as_str(),
        ] {
            let e = TunnelToken::parse(bad).unwrap_err();
            assert!(bad.is_empty() || !e.to_string().contains(bad), "{e}");
        }
    }

    #[test]
    fn debug_hides_the_secret() {
        let t = TunnelToken::parse(&token()).unwrap();
        let shown = format!("{t:?}");
        assert!(shown.contains(ID) && !shown.contains(&token()), "{shown}");
    }
}
