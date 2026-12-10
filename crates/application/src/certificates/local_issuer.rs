use std::sync::Arc;

use futures_util::lock::{Mutex, MutexGuard};

use lar_domain::DomainError;
use lar_domain::auth::Clock;
use lar_domain::certificates::{
    Certificate, CertificateAuthority, CertificateId, CertificateSource, CertificateStatus, CertificateStore,
    LOCAL_CERT_VALIDITY, LocalCa, LocalNames, NetworkIdentity, ServerCertRequest, ServingCertificates,
};

/// The ports the local-authority use cases share, and the one step they all end
/// with: sign a server certificate for today's names, store it and serve it.
#[derive(Clone)]
pub struct LocalIssuer {
    pub(super) authority: Arc<dyn CertificateAuthority>,
    pub(super) store: Arc<dyn CertificateStore>,
    pub(super) serving: Arc<dyn ServingCertificates>,
    pub(super) network: Arc<dyn NetworkIdentity>,
    pub(super) clock: Arc<dyn Clock>,
    /// Enabling, renewing and disabling take turns, from reading the authority
    /// to installing or removing the certificate: otherwise two enables could
    /// create two authorities, or a renewal could re-serve HTTPS after a disable.
    turn: Arc<Mutex<()>>,
}

impl std::fmt::Debug for LocalIssuer {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("LocalIssuer").finish_non_exhaustive()
    }
}

impl LocalIssuer {
    pub fn new(
        authority: Arc<dyn CertificateAuthority>,
        store: Arc<dyn CertificateStore>,
        serving: Arc<dyn ServingCertificates>,
        network: Arc<dyn NetworkIdentity>,
        clock: Arc<dyn Clock>,
    ) -> Self {
        Self {
            authority,
            store,
            serving,
            network,
            clock,
            turn: Arc::default(),
        }
    }

    /// Held for the whole of one enable, renewal or disable.
    pub(super) async fn take_turn(&self) -> MutexGuard<'_, ()> {
        self.turn.lock().await
    }

    /// The names the local certificate should cover right now.
    pub(super) fn wanted_names(&self) -> Result<LocalNames, DomainError> {
        Ok(LocalNames::new(
            &self.network.hostname()?,
            self.network.private_addresses()?,
        ))
    }

    pub(super) async fn issue(&self, ca: &LocalCa, names: LocalNames) -> Result<Certificate, DomainError> {
        let now = self.clock.now();
        let not_after = now + LOCAL_CERT_VALIDITY;
        let request = ServerCertRequest {
            dns_names: names.dns.clone(),
            ips: names.ips.clone(),
            not_before: now,
            not_after,
        };
        let material = self.authority.issue(ca, &request)?;
        let cert = Certificate {
            id: CertificateId::local(),
            source: CertificateSource::Local,
            names: names.all(),
            not_after,
            status: CertificateStatus::Active,
            last_error: None,
            acme_environment: None,
        };
        self.store.save(&cert, &material).await?;
        self.serving.install(&cert, &material)?;
        Ok(cert)
    }
}
