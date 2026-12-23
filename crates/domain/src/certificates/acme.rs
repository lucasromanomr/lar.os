//! Let's Encrypt (ACME) settings, challenges and the ports around them.

use std::fmt;
use std::time::SystemTime;

use async_trait::async_trait;

use super::{AcmeEnvironment, KeyMaterial};
use crate::DomainError;
use crate::gateway::Hostname;

/// How Let's Encrypt checks that the owner controls the domain.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ChallengeMethod {
    /// A file served on port 80. Needs the router to forward 80 and 443; no wildcard.
    Http01,
    /// A TXT record in the domain's DNS. No open port, and allows `*.<domain>`.
    Dns01,
}

/// What the owner configured for their domain.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AcmeSettings {
    pub domain: Hostname,
    pub email: Option<String>,
    /// Use Let's Encrypt's staging environment (untrusted certificates, generous limits).
    pub staging: bool,
    pub method: ChallengeMethod,
}

impl AcmeSettings {
    /// Checks the email and builds the settings. `email` may be empty.
    pub fn new(
        domain: Hostname,
        email: &str,
        staging: bool,
        method: ChallengeMethod,
    ) -> Result<Self, DomainError> {
        let email = email.trim();
        let email = if email.is_empty() {
            None
        } else {
            let valid = email.len() <= 254
                && !email
                    .chars()
                    .any(|c| c.is_whitespace() || c.is_control() || c == ',' || c == ':')
                && email
                    .split_once('@')
                    .is_some_and(|(user, host)| !user.is_empty() && host.contains('.'));
            if !valid {
                return Err(DomainError::Invalid("email address does not look valid".into()));
            }
            Some(email.to_owned())
        };
        Ok(Self {
            domain,
            email,
            staging,
            method,
        })
    }

    /// The Let's Encrypt environment these settings issue from.
    pub fn environment(&self) -> AcmeEnvironment {
        if self.staging {
            AcmeEnvironment::Staging
        } else {
            AcmeEnvironment::Production
        }
    }

    /// Names the certificate covers: the domain, plus `*.<domain>` when DNS-01 allows it.
    pub fn names(&self) -> Vec<String> {
        let domain = self.domain.to_string();
        match self.method {
            // shortcut: HTTP-01 covers only the main domain; per-app names come with the exposure panel.
            ChallengeMethod::Http01 => vec![domain],
            ChallengeMethod::Dns01 => vec![domain.clone(), format!("*.{domain}")],
        }
    }

    /// Stable id of the stored certificate.
    pub fn certificate_id(&self) -> super::CertificateId {
        super::CertificateId::from_stored(format!("acme-{}", self.domain))
    }
}

/// One proof Let's Encrypt asks for.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AcmeChallenge {
    /// Serve `key_authorization` at `/.well-known/acme-challenge/<token>`.
    Http01 {
        token: String,
        key_authorization: String,
    },
    /// Publish a TXT record `name` (e.g. `_acme-challenge.home.example.com`) with `value`.
    Dns01 { name: String, value: String },
}

/// Port, implemented by the application: puts proofs where Let's Encrypt looks.
#[async_trait]
pub trait ChallengeResponder: Send + Sync {
    async fn publish(&self, challenge: &AcmeChallenge) -> Result<(), DomainError>;
    /// Returns once everything published can be seen from the internet.
    async fn wait_until_visible(&self) -> Result<(), DomainError>;
    /// Removes everything published. Runs after success and after failure.
    async fn clean_up(&self);
}

/// A certificate issued by Let's Encrypt.
#[derive(Debug, Clone)]
pub struct Issued {
    pub material: KeyMaterial,
    pub not_after: SystemTime,
}

/// Port: talks ACME to Let's Encrypt.
#[async_trait]
pub trait AcmeClient: Send + Sync {
    async fn issue(
        &self,
        settings: &AcmeSettings,
        responder: &dyn ChallengeResponder,
    ) -> Result<Issued, DomainError>;
}

/// A DNS provider API token. `Debug` never prints it.
#[derive(Clone, PartialEq, Eq)]
pub struct ApiToken(String);

impl ApiToken {
    pub fn parse(raw: &str) -> Result<Self, DomainError> {
        let token = raw.trim();
        let ok = (20..=200).contains(&token.len())
            && token
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_');
        if !ok {
            return Err(DomainError::Invalid(
                "API token does not look like a Cloudflare token".into(),
            ));
        }
        Ok(Self(token.to_owned()))
    }

    /// Accepts a bounded header-safe bearer issued by OAuth.
    pub fn from_grant(raw: &str) -> Result<Self, DomainError> {
        if raw.is_empty() || raw.len() > 8192 || !raw.bytes().all(|b| b.is_ascii_graphic()) {
            return Err(DomainError::external("Cloudflare OAuth", "invalid access token"));
        }
        Ok(Self(raw.to_owned()))
    }

    pub fn expose(&self) -> &str {
        &self.0
    }
}

impl fmt::Debug for ApiToken {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("ApiToken(…)")
    }
}

/// A record LarOS created, so it can delete exactly that one later.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DnsRecordRef {
    pub zone_id: String,
    pub record_id: String,
}

/// Port: a DNS provider's API (Cloudflare first).
#[async_trait]
pub trait DnsProvider: Send + Sync {
    /// `Invalid` when the provider refuses the token.
    async fn verify(&self, token: &ApiToken) -> Result<(), DomainError>;
    async fn create_txt(
        &self,
        token: &ApiToken,
        name: &str,
        value: &str,
    ) -> Result<DnsRecordRef, DomainError>;
    async fn delete(&self, token: &ApiToken, record: &DnsRecordRef) -> Result<(), DomainError>;
    /// Waits (bounded) until public DNS answers `value` for `name`. `Unavailable` on timeout.
    async fn wait_for_txt(&self, name: &str, value: &str) -> Result<(), DomainError>;
}

/// Port: ACME settings and the DNS token at rest.
#[async_trait]
pub trait AcmeSettingsStore: Send + Sync {
    async fn load(&self) -> Result<Option<AcmeSettings>, DomainError>;
    async fn save(&self, settings: &AcmeSettings) -> Result<(), DomainError>;
}

#[cfg(test)]
mod tests {
    use super::*;

    fn domain() -> Hostname {
        Hostname::parse("home.example.com").unwrap()
    }

    #[test]
    fn email_is_optional_but_checked() {
        assert_eq!(
            AcmeSettings::new(domain(), " ", false, ChallengeMethod::Dns01)
                .unwrap()
                .email,
            None
        );
        assert!(AcmeSettings::new(domain(), "me@example.com", false, ChallengeMethod::Dns01).is_ok());
        for bad in ["me", "@x.com", "me@x", "a b@x.com", "a@x.com,b@y.com"] {
            assert!(
                AcmeSettings::new(domain(), bad, false, ChallengeMethod::Dns01).is_err(),
                "{bad}"
            );
        }
    }

    #[test]
    fn dns01_adds_the_wildcard() {
        let s = AcmeSettings::new(domain(), "", false, ChallengeMethod::Dns01).unwrap();
        assert_eq!(s.names(), ["home.example.com", "*.home.example.com"]);
        assert_eq!(s.certificate_id().as_str(), "acme-home.example.com");
        let s = AcmeSettings::new(domain(), "", false, ChallengeMethod::Http01).unwrap();
        assert_eq!(s.names(), ["home.example.com"]);
    }

    #[test]
    fn token_shape_and_redaction() {
        let t = ApiToken::parse(" abcdefghijklmnopqrstuvwxyz0123456789ABCD ").unwrap();
        assert_eq!(format!("{t:?}"), "ApiToken(…)");
        assert!(ApiToken::parse("short").is_err());
        assert!(ApiToken::parse("has spaces in the middle of it ok").is_err());
    }
}
