use lar_domain::DomainError;
use lar_domain::certificates::CertificateId;

use super::LocalIssuer;

/// Use case: stop serving the local certificate and forget the authority. Devices
/// that installed it will have to install a new one if HTTPS is turned on again.
/// Shares the issuer's turn with enabling and renewing, so a renewal already
/// under way can never install a certificate after this returns.
#[derive(Debug, Clone)]
pub struct DisableLocalHttps {
    issuer: LocalIssuer,
}

impl DisableLocalHttps {
    pub fn new(issuer: LocalIssuer) -> Self {
        Self { issuer }
    }

    pub async fn execute(&self) -> Result<(), DomainError> {
        let _turn = self.issuer.take_turn().await;
        let id = CertificateId::local();
        self.issuer.serving.remove(&id);
        self.issuer.store.delete(&id).await?;
        self.issuer.store.delete_ca().await
    }
}

#[cfg(test)]
mod tests {
    use super::super::EnableLocalHttps;
    use lar_domain::certificates::CertificateStore;

    use super::super::fake::Fakes;
    use super::*;

    #[tokio::test]
    async fn removes_certificate_and_authority() {
        let f = Fakes::default();
        EnableLocalHttps::new(f.issuer()).execute().await.unwrap();
        DisableLocalHttps::new(f.issuer()).execute().await.unwrap();
        assert!(f.store.load_ca().await.unwrap().is_none());
        assert!(f.store.list().await.unwrap().is_empty());
        assert!(f.calls().contains(&"remove local".to_owned()));
    }

    #[tokio::test]
    async fn waits_for_an_enable_or_renewal_under_way() {
        let f = Fakes::default();
        let issuer = f.issuer();
        EnableLocalHttps::new(issuer.clone()).execute().await.unwrap();
        let turn = issuer.take_turn().await;
        let disable = DisableLocalHttps::new(issuer.clone());
        let mut pending = Box::pin(disable.execute());
        let waited = tokio::time::timeout(std::time::Duration::from_millis(50), pending.as_mut()).await;
        assert!(waited.is_err(), "disable ran while another step held the turn");
        drop(turn);
        pending.await.unwrap();
        assert!(f.store.load_ca().await.unwrap().is_none());
    }
}
