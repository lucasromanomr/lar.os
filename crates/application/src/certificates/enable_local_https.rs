use lar_domain::DomainError;
use lar_domain::certificates::Certificate;

use super::LocalIssuer;

/// Use case: turn on HTTPS for the home network. Creates the local authority the
/// first time and (re)issues the server certificate for today's names.
#[derive(Debug, Clone)]
pub struct EnableLocalHttps {
    issuer: LocalIssuer,
}

impl EnableLocalHttps {
    pub fn new(issuer: LocalIssuer) -> Self {
        Self { issuer }
    }

    pub async fn execute(&self) -> Result<Certificate, DomainError> {
        let _turn = self.issuer.take_turn().await;
        let ca = match self.issuer.store.load_ca().await? {
            Some(ca) => ca,
            None => {
                let ca = self
                    .issuer
                    .authority
                    .create(&self.issuer.network.hostname()?, self.issuer.clock.now())?;
                self.issuer.store.save_ca(&ca).await?;
                ca
            }
        };
        let names = self.issuer.wanted_names()?;
        self.issuer.issue(&ca, names).await
    }
}

#[cfg(test)]
mod tests {
    use super::super::fake::Fakes;
    use super::*;

    #[tokio::test]
    async fn creates_the_authority_once_and_serves_the_certificate() {
        let f = Fakes::default();
        let enable = EnableLocalHttps::new(f.issuer());
        let cert = enable.execute().await.unwrap();
        assert_eq!(cert.names, ["lar.local", "localhost", "127.0.0.1", "192.168.0.2"]);
        assert_eq!(
            f.calls(),
            ["create ca lar", "save ca", "issue", "save local", "install local"]
        );

        enable.execute().await.unwrap();
        assert_eq!(f.calls().iter().filter(|c| c.starts_with("create")).count(), 1);
    }
}
