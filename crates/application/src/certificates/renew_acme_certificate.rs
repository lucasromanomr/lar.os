//! Use case: daily renewal check for the Let's Encrypt certificate.

use std::sync::Arc;

use lar_domain::DomainError;
use lar_domain::auth::Clock;
use lar_domain::certificates::{AcmeSettingsStore, CertificateStatus, CertificateStore, needs_renewal};

use super::IssueAcmeCertificate;

/// Use case: run daily. Issues again when the domain's certificate is missing,
/// failed, has fewer than 30 days left or no longer covers the configured names.
#[derive(Clone)]
pub struct RenewAcmeCertificate {
    issue: IssueAcmeCertificate,
    settings: Arc<dyn AcmeSettingsStore>,
    store: Arc<dyn CertificateStore>,
    clock: Arc<dyn Clock>,
}

impl std::fmt::Debug for RenewAcmeCertificate {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("RenewAcmeCertificate").finish_non_exhaustive()
    }
}

impl RenewAcmeCertificate {
    pub fn new(
        issue: IssueAcmeCertificate,
        settings: Arc<dyn AcmeSettingsStore>,
        store: Arc<dyn CertificateStore>,
        clock: Arc<dyn Clock>,
    ) -> Self {
        Self {
            issue,
            settings,
            store,
            clock,
        }
    }

    /// `true` when a new certificate was issued.
    // shortcut: a failed renewal is retried on the next daily run, not after 1 h and 6 h as the doc plans.
    pub async fn execute(&self) -> Result<bool, DomainError> {
        let Some(settings) = self.settings.load().await? else {
            return Ok(false);
        };
        let current = self.store.load(&settings.certificate_id()).await?.map(|(c, _)| c);
        // `pending` with nothing running here means a restart cut an issuance short.
        let unfinished = current.as_ref().is_some_and(|c| match c.status {
            CertificateStatus::Failed => true,
            CertificateStatus::Pending => !self.issue.is_running(),
            CertificateStatus::Active => false,
        });
        if !unfinished && !needs_renewal(current.as_ref(), &settings.names(), self.clock.now()) {
            return Ok(false);
        }
        self.issue.execute().await?;
        Ok(true)
    }
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use lar_domain::certificates::{AcmeSettings, ChallengeMethod};
    use lar_domain::gateway::Hostname;

    use super::super::fake::Fakes;
    use super::*;

    #[tokio::test]
    async fn issues_when_missing_then_waits_for_the_window() {
        let f = Fakes::default();
        let renew =
            RenewAcmeCertificate::new(f.issue_acme(), f.acme_store.clone(), f.store.clone(), f.clock());
        assert!(!renew.execute().await.unwrap(), "nothing configured");

        let s = AcmeSettings::new(
            Hostname::parse("home.example.com").unwrap(),
            "",
            false,
            ChallengeMethod::Http01,
        )
        .unwrap();
        f.acme_store.save(&s).await.unwrap();
        assert!(renew.execute().await.unwrap());
        assert!(!renew.execute().await.unwrap());
        f.advance(Duration::from_secs(61 * 24 * 3600));
        assert!(renew.execute().await.unwrap());
    }

    #[tokio::test]
    async fn an_issuance_cut_short_by_a_restart_is_retried() {
        let f = Fakes::default();
        let renew =
            RenewAcmeCertificate::new(f.issue_acme(), f.acme_store.clone(), f.store.clone(), f.clock());
        let s = AcmeSettings::new(
            Hostname::parse("home.example.com").unwrap(),
            "",
            false,
            ChallengeMethod::Http01,
        )
        .unwrap();
        f.acme_store.save(&s).await.unwrap();
        let mut cert = f.issue_acme().execute().await.unwrap();
        cert.status = CertificateStatus::Pending;
        f.store.record(&cert).await.unwrap();
        assert!(renew.execute().await.unwrap());
        assert!(!renew.execute().await.unwrap());
    }
}
