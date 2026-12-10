//! ACME client for Let's Encrypt built on `instant-acme`.
//!
//! One account per directory (production, staging) is created on first use and
//! its credentials are kept next to the certificates, readable by root only.

use std::path::PathBuf;
use std::time::{Duration, SystemTime};

use async_trait::async_trait;
use instant_acme::{
    Account, AccountCredentials, AuthorizationStatus, ChallengeType, Identifier, LetsEncrypt, NewAccount,
    NewOrder, OrderStatus, RetryPolicy,
};
use lar_domain::DomainError;
use lar_domain::certificates::{
    AcmeChallenge, AcmeClient, AcmeSettings, ChallengeMethod, ChallengeResponder, Issued, KeyMaterial,
};

/// Let's Encrypt validates within seconds; a minute covers slow days.
const READY: RetryPolicy = RetryPolicy::new()
    .initial_delay(Duration::from_secs(2))
    .timeout(Duration::from_secs(90));
const CERTIFICATE: RetryPolicy = RetryPolicy::new()
    .initial_delay(Duration::from_secs(1))
    .timeout(Duration::from_secs(60));

/// Implements [`AcmeClient`] against Let's Encrypt (production or staging).
#[derive(Debug)]
pub struct InstantAcmeClient {
    dir: PathBuf,
}

impl InstantAcmeClient {
    /// `dir` is the certificates directory (already `0700`).
    pub fn new(dir: PathBuf) -> Self {
        super::install_crypto_provider();
        Self { dir }
    }

    fn credentials_path(&self, staging: bool) -> PathBuf {
        let name = if staging { "staging" } else { "production" };
        self.dir.join(format!("acme-account-{name}.json"))
    }

    async fn account(&self, settings: &AcmeSettings) -> Result<Account, DomainError> {
        let path = self.credentials_path(settings.staging);
        let builder = Account::builder().map_err(acme)?;
        if let Ok(raw) = tokio::fs::read(&path).await {
            let credentials: AccountCredentials =
                serde_json::from_slice(&raw).map_err(|e| DomainError::external("acme account file", e))?;
            return builder.from_credentials(credentials).await.map_err(acme);
        }
        let contact = settings.email.as_ref().map(|e| format!("mailto:{e}"));
        let contacts: Vec<&str> = contact.iter().map(String::as_str).collect();
        let directory = if settings.staging {
            LetsEncrypt::Staging.url()
        } else {
            LetsEncrypt::Production.url()
        };
        let (account, credentials) = builder
            .create(
                &NewAccount {
                    contact: &contacts,
                    terms_of_service_agreed: true,
                    only_return_existing: false,
                },
                directory.to_owned(),
                None,
            )
            .await
            .map_err(acme)?;
        let json =
            serde_json::to_vec(&credentials).map_err(|e| DomainError::external("acme account file", e))?;
        super::sqlite_certificate_store::write_private(&path, &json).await?;
        Ok(account)
    }
}

#[async_trait]
impl AcmeClient for InstantAcmeClient {
    async fn issue(
        &self,
        settings: &AcmeSettings,
        responder: &dyn ChallengeResponder,
    ) -> Result<Issued, DomainError> {
        let account = self.account(settings).await?;
        let identifiers: Vec<Identifier> = settings.names().into_iter().map(Identifier::Dns).collect();
        let mut order = account
            .new_order(&NewOrder::new(&identifiers))
            .await
            .map_err(acme)?;
        let kind = match settings.method {
            ChallengeMethod::Http01 => ChallengeType::Http01,
            ChallengeMethod::Dns01 => ChallengeType::Dns01,
        };

        // Publish every proof first, wait until the internet sees them, and
        // only then tell Let's Encrypt to look; otherwise it may check too early.
        let mut pending = 0;
        let mut authorizations = order.authorizations();
        while let Some(authz) = authorizations.next().await {
            let mut authz = authz.map_err(acme)?;
            if authz.status == AuthorizationStatus::Valid {
                continue;
            }
            let challenge = authz
                .challenge(kind.clone())
                .ok_or_else(|| DomainError::Invalid("Let's Encrypt offered no usable challenge".into()))?;
            let proof = challenge.key_authorization();
            let published = match kind {
                ChallengeType::Dns01 => {
                    let Identifier::Dns(domain) = challenge.identifier().identifier else {
                        return Err(DomainError::Invalid("unexpected identifier".into()));
                    };
                    AcmeChallenge::Dns01 {
                        name: format!("_acme-challenge.{domain}"),
                        value: proof.dns_value(),
                    }
                }
                _ => AcmeChallenge::Http01 {
                    token: challenge.token.clone(),
                    key_authorization: proof.as_str().to_owned(),
                },
            };
            responder.publish(&published).await?;
            pending += 1;
        }
        if pending > 0 {
            responder.wait_until_visible().await?;
        }

        let mut authorizations = order.authorizations();
        while let Some(authz) = authorizations.next().await {
            let mut authz = authz.map_err(acme)?;
            if authz.status != AuthorizationStatus::Pending {
                continue;
            }
            if let Some(mut challenge) = authz.challenge(kind.clone()) {
                challenge.set_ready().await.map_err(acme)?;
            }
        }

        let status = order.poll_ready(&READY).await.map_err(acme)?;
        if status != OrderStatus::Ready {
            return Err(DomainError::Invalid(format!(
                "Let's Encrypt did not accept the proof (order {status:?})"
            )));
        }
        let key_pem = order.finalize().await.map_err(acme)?;
        let chain_pem = order.poll_certificate(&CERTIFICATE).await.map_err(acme)?;
        let not_after = not_after(&chain_pem)?;
        Ok(Issued {
            material: KeyMaterial { chain_pem, key_pem },
            not_after,
        })
    }
}

fn acme(e: instant_acme::Error) -> DomainError {
    DomainError::external("acme", e)
}

/// End of validity of the first (leaf) certificate in a PEM chain.
fn not_after(chain_pem: &str) -> Result<SystemTime, DomainError> {
    let (_, pem) = x509_parser::pem::parse_x509_pem(chain_pem.as_bytes())
        .map_err(|e| DomainError::external("certificate pem", e))?;
    let cert = pem
        .parse_x509()
        .map_err(|e| DomainError::external("certificate", e))?;
    let secs = u64::try_from(cert.validity().not_after.timestamp())
        .map_err(|_| DomainError::Invalid("certificate ends before 1970".into()))?;
    Ok(SystemTime::UNIX_EPOCH + Duration::from_secs(secs))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_the_leaf_end_date() {
        let key = rcgen::KeyPair::generate().unwrap();
        let mut params = rcgen::CertificateParams::new(vec!["lar.example".into()]).unwrap();
        params.not_after = rcgen::date_time_ymd(2031, 1, 2);
        let pem = params.self_signed(&key).unwrap().pem();
        let end = not_after(&pem).unwrap();
        let secs = end.duration_since(SystemTime::UNIX_EPOCH).unwrap().as_secs();
        assert_eq!(secs, 1_925_078_400);
    }

    #[test]
    fn garbage_is_an_error() {
        assert!(not_after("not a certificate").is_err());
    }

    #[test]
    fn one_account_file_per_directory() {
        let client = InstantAcmeClient::new(PathBuf::from("/x"));
        assert_ne!(client.credentials_path(true), client.credentials_path(false));
    }
}
