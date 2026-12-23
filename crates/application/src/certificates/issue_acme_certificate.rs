//! Use case: issue the Let's Encrypt certificate for the configured domain.

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use lar_domain::DomainError;
use lar_domain::certificates::{
    AcmeClient, AcmeSettings, AcmeSettingsStore, Certificate, CertificateSource, CertificateStatus,
    CertificateStore, ChallengeResponder, DnsProvider, ServingCertificates,
};

use lar_domain::cloudflare::CloudflareCredential;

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
    credential: Arc<dyn CloudflareCredential>,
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

/// An issuance reserved by [`IssueAcmeCertificate::prepare`]. Hand it to
/// [`IssueAcmeCertificate::run`]; dropping it unused frees the reservation.
pub struct IssueTicket {
    _running: Running,
}

impl std::fmt::Debug for IssueTicket {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("IssueTicket").finish_non_exhaustive()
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
        credential: Arc<dyn CloudflareCredential>,
    ) -> Self {
        Self {
            acme,
            settings,
            store,
            serving,
            dns,
            tokens,
            credential,
            running: Arc::default(),
        }
    }

    /// Checks what an issuance needs and reserves it, so a second request gets
    /// `Conflict` right away instead of a background failure. The caller then
    /// passes the ticket to [`Self::run`], usually in the background.
    pub async fn prepare(&self) -> Result<IssueTicket, DomainError> {
        if self.settings.load().await?.is_none() {
            return Err(DomainError::Invalid("set up a domain first".into()));
        }
        if self.running.swap(true, Ordering::SeqCst) {
            return Err(DomainError::Conflict(
                "a certificate is already being issued".into(),
            ));
        }
        Ok(IssueTicket {
            _running: Running(self.running.clone()),
        })
    }

    /// Whether an issuance is under way in this process.
    pub(super) fn is_running(&self) -> bool {
        self.running.load(Ordering::SeqCst)
    }

    /// [`Self::prepare`] then [`Self::run`].
    pub async fn execute(&self) -> Result<Certificate, DomainError> {
        let ticket = self.prepare().await?;
        self.run(ticket).await
    }

    pub async fn run(&self, ticket: IssueTicket) -> Result<Certificate, DomainError> {
        let _running = ticket;
        let settings = self
            .settings
            .load()
            .await?
            .ok_or_else(|| DomainError::Invalid("set up a domain first".into()))?;
        let id = settings.certificate_id();
        let previous = self.store.load(&id).await?.map(|(c, _)| c);
        // Until the new certificate is stored, the row keeps describing the
        // files on disk: the previous names and end date (or none at all).
        let mut cert = Certificate {
            id,
            source: CertificateSource::Acme,
            names: previous
                .as_ref()
                .map_or_else(|| settings.names(), |c| c.names.clone()),
            not_after: previous.as_ref().map_or(std::time::UNIX_EPOCH, |c| c.not_after),
            status: CertificateStatus::Pending,
            last_error: None,
            acme_environment: previous.as_ref().and_then(|c| c.acme_environment),
        };
        self.store.record(&cert).await?;
        // Every failure after the pending row lands in `failed` with its reason.
        match self.attempt(&settings, &mut cert).await {
            Ok(()) => Ok(cert),
            Err(e) => {
                // The previous certificate, if any, keeps being served until it ends.
                cert.status = CertificateStatus::Failed;
                cert.last_error = Some(e.to_string());
                self.store.record(&cert).await?;
                Err(e)
            }
        }
    }

    /// Orders, stores and serves. `cert` takes the new names and end date only
    /// once the new files are stored, so it always matches what is on disk.
    async fn attempt(&self, settings: &AcmeSettings, cert: &mut Certificate) -> Result<(), DomainError> {
        let responder = Responder::new(self.tokens.clone(), self.dns.clone(), self.credential.clone());
        let issued = self.acme.issue(settings, &responder).await;
        responder.clean_up().await;
        let issued = issued?;
        let stored = Certificate {
            names: settings.names(),
            not_after: issued.not_after,
            status: CertificateStatus::Active,
            acme_environment: Some(settings.environment()),
            ..cert.clone()
        };
        self.store.save(&stored, &issued.material).await?;
        *cert = stored;
        self.serving.install(cert, &issued.material)
    }
}

#[cfg(test)]
mod tests {
    use lar_domain::certificates::{AcmeEnvironment, ApiToken, ChallengeMethod, needs_renewal};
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
        assert_eq!(cert.acme_environment, Some(AcmeEnvironment::Production));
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

    #[tokio::test]
    async fn a_second_request_is_refused_while_the_first_is_reserved() {
        let f = Fakes::default();
        configured(&f, ChallengeMethod::Dns01).await;
        let issue = f.issue_acme();
        let ticket = issue.prepare().await.unwrap();
        assert!(matches!(issue.prepare().await, Err(DomainError::Conflict(_))));
        issue.run(ticket).await.unwrap();
        assert!(issue.prepare().await.is_ok(), "the reservation ends with the run");
    }

    #[tokio::test]
    async fn a_failed_change_keeps_the_names_of_the_stored_certificate() {
        let f = Fakes::default();
        configured(&f, ChallengeMethod::Http01).await;
        let first = f.issue_acme().execute().await.unwrap();
        assert_eq!(first.names, ["home.example.com"]);

        configured(&f, ChallengeMethod::Dns01).await;
        f.fail_acme();
        assert!(f.issue_acme().execute().await.is_err());
        let listed = f.store.list().await.unwrap();
        assert_eq!(listed[0].status, CertificateStatus::Failed);
        assert_eq!(listed[0].names, first.names);
        assert_eq!(listed[0].not_after, first.not_after);
        assert_eq!(listed[0].acme_environment, first.acme_environment);
    }
}
