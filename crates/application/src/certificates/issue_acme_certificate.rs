//! Use case: issue the Let's Encrypt certificate for the configured domain.

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use lar_domain::DomainError;
use lar_domain::certificates::{
    AcmeClient, AcmeSettingsStore, Certificate, CertificateSource, CertificateStatus, CertificateStore,
    ChallengeResponder, DnsProvider, ServingCertificates,
};

use super::Http01Tokens;
use super::responder::Responder;

/// Use case: get (or renew) the Let's Encrypt certificate for the configured
/// domain. Records `pending`, then `active` or `failed` with the reason, so the
/// UI can follow it. One issuance at a time; a second call gets `Conflict`.
#[derive(Clone)]
pub struct IssueAcmeCertificate {
    acme: Arc<dyn AcmeClient>,
    settings: Arc<dyn AcmeSettingsStore>,
    store: Arc<dyn CertificateStore>,
    serving: Arc<dyn ServingCertificates>,
    dns: Arc<dyn DnsProvider>,
    tokens: Http01Tokens,
    running: Arc<AtomicBool>,
}

impl std::fmt::Debug for IssueAcmeCertificate {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("IssueAcmeCertificate").finish_non_exhaustive()
    }
}

/// Clears the "running" flag however the issuance ends.
struct Running(Arc<AtomicBool>);
impl Drop for Running {
    fn drop(&mut self) {
        self.0.store(false, Ordering::SeqCst);
    }
}

impl IssueAcmeCertificate {
    pub fn new(
        acme: Arc<dyn AcmeClient>,
        settings: Arc<dyn AcmeSettingsStore>,
        store: Arc<dyn CertificateStore>,
        serving: Arc<dyn ServingCertificates>,
        dns: Arc<dyn DnsProvider>,
        tokens: Http01Tokens,
    ) -> Self {
        Self {
            acme,
            settings,
            store,
            serving,
            dns,
            tokens,
            running: Arc::default(),
        }
    }

    /// Checks what an issuance needs and marks it started. The caller runs
    /// [`Self::execute`] next, usually in the background.
    pub async fn prepare(&self) -> Result<(), DomainError> {
        if self.settings.load().await?.is_none() {
            return Err(DomainError::Invalid("set up a domain first".into()));
        }
        if self.running.load(Ordering::SeqCst) {
            return Err(DomainError::Conflict(
                "a certificate is already being issued".into(),
            ));
        }
        Ok(())
    }

    pub async fn execute(&self) -> Result<Certificate, DomainError> {
        if self.running.swap(true, Ordering::SeqCst) {
            return Err(DomainError::Conflict(
                "a certificate is already being issued".into(),
            ));
        }
        let _running = Running(self.running.clone());
        let settings = self
            .settings
            .load()
            .await?
            .ok_or_else(|| DomainError::Invalid("set up a domain first".into()))?;
        let previous = self.store.load(&settings.certificate_id()).await?.map(|(c, _)| c);
        let mut cert = Certificate {
            id: settings.certificate_id(),
            source: CertificateSource::Acme,
            names: settings.names(),
            // Until it is issued, the old end date (or "now") is the honest answer.
            not_after: previous.as_ref().map_or(std::time::UNIX_EPOCH, |c| c.not_after),
            status: CertificateStatus::Pending,
            last_error: None,
        };
        self.store.record(&cert).await?;

        let responder = Responder::new(
            self.tokens.clone(),
            self.dns.clone(),
            self.settings.load_cloudflare_token().await?,
        );
        let issued = self.acme.issue(&settings, &responder).await;
        responder.clean_up().await;
        match issued {
            Ok(issued) => {
                cert.not_after = issued.not_after;
                cert.status = CertificateStatus::Active;
                self.store.save(&cert, &issued.material).await?;
                self.serving.install(&cert, &issued.material)?;
                Ok(cert)
            }
            Err(e) => {
                // The previous certificate, if any, keeps being served until it ends.
                cert.status = CertificateStatus::Failed;
                cert.last_error = Some(e.to_string());
                self.store.record(&cert).await?;
                Err(e)
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use lar_domain::certificates::{AcmeSettings, ApiToken, ChallengeMethod, needs_renewal};
    use lar_domain::gateway::Hostname;

    use super::super::fake::Fakes;
    use super::*;

    async fn configured(f: &Fakes, method: ChallengeMethod) {
        let s = AcmeSettings::new(Hostname::parse("home.example.com").unwrap(), "", false, method).unwrap();
        f.acme_store.save(&s).await.unwrap();
        f.acme_store
            .save_cloudflare_token(&ApiToken::parse("abcdefghijklmnopqrstuvwxyz").unwrap())
            .await
            .unwrap();
    }

    #[tokio::test]
    async fn needs_settings() {
        let f = Fakes::default();
        assert!(matches!(
            f.issue_acme().prepare().await,
            Err(DomainError::Invalid(_))
        ));
    }

    #[tokio::test]
    async fn dns01_publishes_waits_issues_and_cleans_up() {
        let f = Fakes::default();
        configured(&f, ChallengeMethod::Dns01).await;
        let cert = f.issue_acme().execute().await.unwrap();
        assert_eq!(cert.status, CertificateStatus::Active);
        assert_eq!(cert.names, ["home.example.com", "*.home.example.com"]);
        assert!(!needs_renewal(Some(&cert), &cert.names, f.now()));
        let calls = f.calls();
        let order: Vec<&str> = calls
            .iter()
            .map(String::as_str)
            .filter(|c| c.starts_with("dns") || c.starts_with("acme") || c.starts_with("install"))
            .collect();
        assert_eq!(
            order,
            [
                "acme issue",
                "dns create _acme-challenge.home.example.com",
                "dns wait _acme-challenge.home.example.com",
                "dns delete",
                "install acme-home.example.com"
            ]
        );
    }

    #[tokio::test]
    async fn http01_tokens_are_answered_only_during_the_order() {
        let f = Fakes::default();
        configured(&f, ChallengeMethod::Http01).await;
        f.issue_acme().execute().await.unwrap();
        assert!(
            f.calls()
                .contains(&"acme saw token tok-1 = tok-1.auth".to_owned())
        );
        assert_eq!(f.tokens.answer("tok-1"), None);
    }

    #[tokio::test]
    async fn failure_is_recorded_and_nothing_is_served() {
        let f = Fakes::default();
        configured(&f, ChallengeMethod::Dns01).await;
        f.fail_acme();
        assert!(f.issue_acme().execute().await.is_err());
        let listed = f.store.list().await.unwrap();
        assert_eq!(listed[0].status, CertificateStatus::Failed);
        assert!(
            listed[0]
                .last_error
                .as_deref()
                .unwrap()
                .contains("rate limited by test")
        );
        assert!(!f.calls().iter().any(|c| c.starts_with("install")));
        assert!(
            f.calls().contains(&"dns delete".to_owned()),
            "records are cleaned after a failure too"
        );
    }
}
