use crate::DomainError;

/// Who keeps the name.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DdnsProvider {
    /// duckdns.org: a subdomain and the account token.
    DuckDns,
    /// A record in a Cloudflare zone, changed with an API token that may edit DNS.
    Cloudflare,
    /// Any provider with an update link: the link holds `{ip}` where the address goes.
    Custom,
}

impl DdnsProvider {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::DuckDns => "duckdns",
            Self::Cloudflare => "cloudflare",
            Self::Custom => "custom",
        }
    }

    pub fn parse(s: &str) -> Result<Self, DomainError> {
        match s {
            "duckdns" => Ok(Self::DuckDns),
            "cloudflare" => Ok(Self::Cloudflare),
            "custom" => Ok(Self::Custom),
            _ => Err(DomainError::invalid("ddns_provider_invalid", "unknown provider")),
        }
    }
}

/// What to keep up to date. `secret` is the DuckDNS token, the Cloudflare API token or the
/// custom update link (which usually carries a password); it never leaves the server.
#[derive(Clone, PartialEq, Eq)]
pub struct DdnsConfig {
    pub provider: DdnsProvider,
    /// DuckDNS: the subdomain alone. Cloudflare: the full name. Custom: the name shown.
    pub hostname: String,
    pub secret: String,
    pub enabled: bool,
}

impl std::fmt::Debug for DdnsConfig {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("DdnsConfig")
            .field("provider", &self.provider)
            .field("hostname", &self.hostname)
            .field("enabled", &self.enabled)
            .finish_non_exhaustive()
    }
}

fn label_ok(l: &str) -> bool {
    !l.is_empty()
        && l.len() <= 63
        && l.chars().all(|c| c.is_ascii_alphanumeric() || c == '-')
        && !l.starts_with('-')
        && !l.ends_with('-')
}

fn bad_host() -> DomainError {
    DomainError::invalid("ddns_hostname_invalid", "not a valid name")
}

impl DdnsConfig {
    /// Checks and tidies the fields for the provider.
    pub fn new(
        provider: DdnsProvider,
        hostname: &str,
        secret: &str,
        enabled: bool,
    ) -> Result<Self, DomainError> {
        let host = hostname.trim().trim_end_matches('.').to_ascii_lowercase();
        let secret = secret.trim().to_owned();
        let hostname = match provider {
            DdnsProvider::DuckDns => {
                let sub = host.strip_suffix(".duckdns.org").unwrap_or(&host).to_owned();
                if !label_ok(&sub) {
                    return Err(bad_host());
                }
                sub
            }
            DdnsProvider::Cloudflare => {
                let labels: Vec<&str> = host.split('.').collect();
                if labels.len() < 2 || host.len() > 253 || !labels.iter().all(|l| label_ok(l)) {
                    return Err(bad_host());
                }
                host
            }
            DdnsProvider::Custom => {
                if !secret.starts_with("https://")
                    || !secret.contains("{ip}")
                    || secret.chars().any(char::is_whitespace)
                {
                    return Err(DomainError::invalid(
                        "ddns_link_invalid",
                        "the link must be https and contain {ip}",
                    ));
                }
                if host.chars().count() > 253 {
                    return Err(bad_host());
                }
                host
            }
        };
        if secret.is_empty() || secret.len() > 2000 {
            return Err(DomainError::invalid(
                "ddns_secret_invalid",
                "token or link missing",
            ));
        }
        Ok(Self {
            provider,
            hostname,
            secret,
            enabled,
        })
    }

    /// The full name this keeps pointing home (`<sub>.duckdns.org` for DuckDNS).
    pub fn full_name(&self) -> String {
        match self.provider {
            DdnsProvider::DuckDns => format!("{}.duckdns.org", self.hostname),
            _ => self.hostname.clone(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn duckdns_takes_the_subdomain_alone() {
        let c = DdnsConfig::new(DdnsProvider::DuckDns, "MinhaCasa.duckdns.org", " tok ", true).unwrap();
        assert_eq!((c.hostname.as_str(), c.secret.as_str()), ("minhacasa", "tok"));
        assert_eq!(c.full_name(), "minhacasa.duckdns.org");
        assert!(DdnsConfig::new(DdnsProvider::DuckDns, "a b", "t", true).is_err());
    }

    #[test]
    fn cloudflare_needs_a_full_name() {
        assert!(DdnsConfig::new(DdnsProvider::Cloudflare, "home.example.com.", "t", true).is_ok());
        assert_eq!(
            DdnsConfig::new(DdnsProvider::Cloudflare, "home", "t", true)
                .unwrap_err()
                .code(),
            Some("ddns_hostname_invalid")
        );
    }

    #[test]
    fn custom_links_are_https_with_a_place_for_the_address() {
        assert!(DdnsConfig::new(DdnsProvider::Custom, "", "https://x.example/u?ip={ip}", true).is_ok());
        let e = DdnsConfig::new(DdnsProvider::Custom, "", "http://x.example/u?ip={ip}", true).unwrap_err();
        assert_eq!(e.code(), Some("ddns_link_invalid"));
        assert_eq!(
            DdnsConfig::new(DdnsProvider::DuckDns, "casa", "", true)
                .unwrap_err()
                .code(),
            Some("ddns_secret_invalid")
        );
    }

    #[test]
    fn secrets_stay_out_of_debug() {
        let c = DdnsConfig::new(DdnsProvider::DuckDns, "casa", "very-secret", true).unwrap();
        assert!(!format!("{c:?}").contains("very-secret"));
    }
}
