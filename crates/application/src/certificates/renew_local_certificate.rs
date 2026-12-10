use lar_domain::DomainError;
use lar_domain::certificates::{CertificateId, needs_renewal};

use super::LocalIssuer;

/// Use case: run hourly. Re-issues the local certificate when it is close to its
/// end or the machine's names or addresses changed. Does nothing while local
/// HTTPS is off (no authority).
#[derive(Debug, Clone)]
pub struct RenewLocalCertificate {
    issuer: LocalIssuer,
}

impl RenewLocalCertificate {
    pub fn new(issuer: LocalIssuer) -> Self {
        Self { issuer }
    }

    /// `true` when a new certificate was issued.
    pub async fn execute(&self) -> Result<bool, DomainError> {
        let _turn = self.issuer.take_turn().await;
        let Some(ca) = self.issuer.store.load_ca().await? else {
            return Ok(false);
        };
        let current = self
            .issuer
            .store
            .load(&CertificateId::local())
            .await?
            .map(|(c, _)| c);
        let names = self.issuer.wanted_names()?;
        if !needs_renewal(current.as_ref(), &names.all(), self.issuer.clock.now()) {
            return Ok(false);
        }
        self.issuer.issue(&ca, names).await?;
        Ok(true)
    }
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use super::super::EnableLocalHttps;
    use super::super::fake::Fakes;
    use super::*;

    #[tokio::test]
    async fn off_means_nothing_to_do() {
        let f = Fakes::default();
        assert!(!RenewLocalCertificate::new(f.issuer()).execute().await.unwrap());
        assert!(f.calls().is_empty());
    }

    #[tokio::test]
    async fn renews_on_new_address_or_near_the_end_only() {
        let f = Fakes::default();
        EnableLocalHttps::new(f.issuer()).execute().await.unwrap();
        let renew = RenewLocalCertificate::new(f.issuer());
        assert!(!renew.execute().await.unwrap());

        f.add_address("10.0.0.5");
        assert!(renew.execute().await.unwrap());
        assert!(!renew.execute().await.unwrap());

        f.advance(Duration::from_secs(61 * 24 * 3600));
        assert!(renew.execute().await.unwrap());
    }
}
