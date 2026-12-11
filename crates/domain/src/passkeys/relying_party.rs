//! The name a passkey is bound to, taken from the page origin.

use std::net::IpAddr;

use crate::DomainError;

/// Host name (relying party ID) and exact origin of the page asking for a passkey.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RelyingParty {
    pub id: String,
    pub origin: String,
}

impl RelyingParty {
    /// From the `Origin` header of the request. Browsers only allow passkeys over HTTPS (or
    /// plain HTTP on `localhost`) and on a name, never a bare IP address; saying so up front
    /// gives the user a clear message instead of a browser error.
    pub fn from_origin(origin: &str) -> Result<Self, DomainError> {
        let (scheme, rest) = origin.split_once("://").ok_or_else(Self::bad)?;
        let host = if rest.starts_with('[') {
            rest.find(']').map_or(rest, |end| &rest[..=end])
        } else {
            match rest.rsplit_once(':') {
                Some((host, port)) if port.bytes().all(|b| b.is_ascii_digit()) => host,
                _ => rest,
            }
        };
        if host.is_empty() || rest.contains('/') {
            return Err(Self::bad());
        }
        let bare = host.trim_start_matches('[').trim_end_matches(']');
        if bare.parse::<IpAddr>().is_ok() {
            return Err(DomainError::invalid(
                "passkeys_need_name",
                "passkeys need a host name, not an IP address",
            ));
        }
        let local = host == "localhost";
        if scheme != "https" && !(scheme == "http" && local) {
            return Err(DomainError::invalid("passkeys_need_https", "passkeys need HTTPS"));
        }
        Ok(Self {
            id: host.to_ascii_lowercase(),
            origin: origin.to_owned(),
        })
    }

    fn bad() -> DomainError {
        DomainError::Invalid("malformed Origin header".into())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn takes_the_host_from_the_origin() {
        let rp = RelyingParty::from_origin("https://lar.tail1234.ts.net").unwrap();
        assert_eq!(rp.id, "lar.tail1234.ts.net");
        assert_eq!(
            RelyingParty::from_origin("https://Casa.Example:8443").unwrap().id,
            "casa.example"
        );
        assert_eq!(
            RelyingParty::from_origin("http://localhost:5173").unwrap().id,
            "localhost"
        );
    }

    #[test]
    fn refuses_addresses_and_plain_http() {
        let code = |o: &str| RelyingParty::from_origin(o).unwrap_err().code();
        assert_eq!(code("https://192.168.8.181"), Some("passkeys_need_name"));
        assert_eq!(code("https://[fd7a::1]:443"), Some("passkeys_need_name"));
        assert_eq!(code("http://lar.local"), Some("passkeys_need_https"));
        assert!(RelyingParty::from_origin("lar.local").is_err());
        assert!(RelyingParty::from_origin("https://a/b").is_err());
    }
}
