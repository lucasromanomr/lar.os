use std::fmt;
use std::time::{Duration, SystemTime};

/// Renew any certificate this close to its end.
pub const RENEW_BEFORE: Duration = Duration::from_secs(30 * 24 * 3600);

/// Stable id of a stored certificate: `local`, `tailscale`, or `acme-<domain>`.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct CertificateId(String);

impl CertificateId {
    pub fn local() -> Self {
        Self("local".into())
    }

    /// For ids that come back from storage; they were valid when written.
    pub fn from_stored(id: impl Into<String>) -> Self {
        Self(id.into())
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl fmt::Display for CertificateId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CertificateSource {
    /// Signed by the authority LarOS created for the home network.
    Local,
    /// Issued by Let's Encrypt for the owner's domain.
    Acme,
    /// The machine's `*.ts.net` certificate from Tailscale.
    Tailscale,
}

/// The Let's Encrypt directory a certificate came from.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AcmeEnvironment {
    /// Trusted certificates, strict issuance limits.
    Production,
    /// Untrusted test certificates, generous limits.
    Staging,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CertificateStatus {
    Active,
    Pending,
    Failed,
}

/// What LarOS knows about a certificate. The key never lives here.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Certificate {
    pub id: CertificateId,
    pub source: CertificateSource,
    /// DNS names and IP addresses it covers, as written in the certificate.
    pub names: Vec<String>,
    pub not_after: SystemTime,
    pub status: CertificateStatus,
    pub last_error: Option<String>,
    /// For Let's Encrypt certificates, the environment that issued the files on
    /// disk. `None` for other sources and for certificates recorded before
    /// LarOS kept it.
    pub acme_environment: Option<AcmeEnvironment>,
}

impl Certificate {
    /// Whether the files on disk came from `wanted`. An unknown environment
    /// counts as another one, so a certificate of unknown origin is replaced.
    pub fn issued_by(&self, wanted: AcmeEnvironment) -> bool {
        self.acme_environment == Some(wanted)
    }
}

/// PEM chain and private key. `Debug` never prints the key.
#[derive(Clone, PartialEq, Eq)]
pub struct KeyMaterial {
    pub chain_pem: String,
    pub key_pem: String,
}

impl fmt::Debug for KeyMaterial {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("KeyMaterial").finish_non_exhaustive()
    }
}

/// True when `cert` is missing, near its end, or no longer covers `wanted` names.
pub fn needs_renewal(cert: Option<&Certificate>, wanted: &[String], now: SystemTime) -> bool {
    let Some(cert) = cert else { return true };
    let ends_soon = cert
        .not_after
        .duration_since(now)
        .map_or(true, |left| left < RENEW_BEFORE);
    let mut have = cert.names.clone();
    let mut want = wanted.to_vec();
    have.sort();
    want.sort();
    ends_soon || have != want
}

#[cfg(test)]
mod tests {
    use super::*;

    fn cert(days_left: u64, names: &[&str]) -> Certificate {
        Certificate {
            id: CertificateId::local(),
            source: CertificateSource::Local,
            names: names.iter().map(|n| (*n).to_owned()).collect(),
            not_after: SystemTime::UNIX_EPOCH + Duration::from_secs(1_000_000 + days_left * 86_400),
            status: CertificateStatus::Active,
            last_error: None,
            acme_environment: None,
        }
    }

    const NOW: SystemTime = SystemTime::UNIX_EPOCH;

    fn now() -> SystemTime {
        NOW + Duration::from_secs(1_000_000)
    }

    #[test]
    fn renews_missing_expiring_or_changed() {
        let wanted = vec!["lar".to_owned(), "192.168.0.2".to_owned()];
        assert!(needs_renewal(None, &wanted, now()));
        assert!(needs_renewal(
            Some(&cert(29, &["lar", "192.168.0.2"])),
            &wanted,
            now()
        ));
        assert!(needs_renewal(
            Some(&cert(80, &["lar", "192.168.0.3"])),
            &wanted,
            now()
        ));
        assert!(!needs_renewal(
            Some(&cert(80, &["192.168.0.2", "lar"])),
            &wanted,
            now()
        ));
    }

    #[test]
    fn an_unknown_environment_is_not_the_wanted_one() {
        let mut c = cert(80, &["lar"]);
        assert!(!c.issued_by(AcmeEnvironment::Production));
        c.acme_environment = Some(AcmeEnvironment::Staging);
        assert!(c.issued_by(AcmeEnvironment::Staging));
        assert!(!c.issued_by(AcmeEnvironment::Production));
    }

    #[test]
    fn expired_counts_as_ending() {
        let mut c = cert(0, &["lar"]);
        c.not_after = NOW;
        assert!(needs_renewal(Some(&c), &["lar".to_owned()], now()));
    }

    #[test]
    fn key_material_debug_hides_the_key() {
        let m = KeyMaterial {
            chain_pem: "chain".into(),
            key_pem: "SECRET".into(),
        };
        assert!(!format!("{m:?}").contains("SECRET"));
    }
}
