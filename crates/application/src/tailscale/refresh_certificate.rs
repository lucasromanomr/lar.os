//! Use case: keep the `ts.net` certificate current and served.

use std::sync::Arc;

use lar_domain::DomainError;
use lar_domain::certificates::{
    Certificate, CertificateId, CertificateSource, CertificateStatus, CertificateStore, ServingCertificates,
};
use lar_domain::tailscale::TailscaleClient;

/// Id of the Tailscale certificate in the certificate store.
pub const TAILSCALE_CERTIFICATE_ID: &str = "tailscale";

/// Use case: run daily and after connecting. When the tailnet allows HTTPS,
/// asks Tailscale for the machine's certificate (Tailscale renews it only when
/// it is close to its end) and serves it when it changed.
#[derive(Clone)]
pub struct RefreshTailscaleCertificate {
    client: Arc<dyn TailscaleClient>,
    store: Arc<dyn CertificateStore>,
    serving: Arc<dyn ServingCertificates>,
}

impl std::fmt::Debug for RefreshTailscaleCertificate {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("RefreshTailscaleCertificate")
            .finish_non_exhaustive()
    }
}

impl RefreshTailscaleCertificate {
    pub fn new(
        client: Arc<dyn TailscaleClient>,
        store: Arc<dyn CertificateStore>,
        serving: Arc<dyn ServingCertificates>,
    ) -> Self {
        Self {
            client,
            store,
            serving,
        }
    }

    /// `true` when a new certificate is now served.
    pub async fn execute(&self) -> Result<bool, DomainError> {
        let status = self.client.status().await?;
        let Some(name) = status.certificate_name() else {
            return Ok(false);
        };
        let issued = self.client.certificate(name).await?;
        let id = CertificateId::from_stored(TAILSCALE_CERTIFICATE_ID);
        let unchanged = self
            .store
            .load(&id)
            .await?
            .is_some_and(|(c, m)| c.names == [name] && m.chain_pem == issued.material.chain_pem);
        if unchanged {
            return Ok(false);
        }
        let cert = Certificate {
            id,
            source: CertificateSource::Tailscale,
            names: vec![name.to_owned()],
            not_after: issued.not_after,
            status: CertificateStatus::Active,
            last_error: None,
            acme_environment: None,
        };
        self.store.save(&cert, &issued.material).await?;
        self.serving.install(&cert, &issued.material)?;
        Ok(true)
    }
}

#[cfg(test)]
mod tests {
    use std::collections::HashMap;
    use std::sync::Mutex;

    use async_trait::async_trait;
    use lar_domain::certificates::{KeyMaterial, LocalCa};
    use lar_domain::tailscale::TailscaleState;

    use super::super::fake::FakeClient;
    use super::*;

    #[derive(Default)]
    struct Store(Mutex<HashMap<String, (Certificate, KeyMaterial)>>);

    #[async_trait]
    impl CertificateStore for Store {
        async fn load_ca(&self) -> Result<Option<LocalCa>, DomainError> {
            Ok(None)
        }
        async fn save_ca(&self, _: &LocalCa) -> Result<(), DomainError> {
            Ok(())
        }
        async fn delete_ca(&self) -> Result<(), DomainError> {
            Ok(())
        }
        async fn list(&self) -> Result<Vec<Certificate>, DomainError> {
            Ok(self.0.lock().unwrap().values().map(|(c, _)| c.clone()).collect())
        }
        async fn load(&self, id: &CertificateId) -> Result<Option<(Certificate, KeyMaterial)>, DomainError> {
            Ok(self.0.lock().unwrap().get(id.as_str()).cloned())
        }
        async fn save(&self, c: &Certificate, m: &KeyMaterial) -> Result<(), DomainError> {
            self.0
                .lock()
                .unwrap()
                .insert(c.id.to_string(), (c.clone(), m.clone()));
            Ok(())
        }
        async fn record(&self, _: &Certificate) -> Result<(), DomainError> {
            Ok(())
        }
        async fn delete(&self, _: &CertificateId) -> Result<(), DomainError> {
            Ok(())
        }
    }

    #[derive(Default)]
    struct Serving(Mutex<Vec<String>>);
    impl ServingCertificates for Serving {
        fn install(&self, c: &Certificate, _: &KeyMaterial) -> Result<(), DomainError> {
            self.0.lock().unwrap().push(c.names.join(","));
            Ok(())
        }
        fn remove(&self, _: &CertificateId) {}
    }

    #[tokio::test]
    async fn serves_the_tailnet_certificate_once() {
        let fake = FakeClient::new(TailscaleState::Running);
        let serving = Arc::new(Serving::default());
        let refresh = RefreshTailscaleCertificate::new(
            Arc::new(fake.clone()),
            Arc::new(Store::default()),
            serving.clone(),
        );
        assert!(
            !refresh.execute().await.unwrap(),
            "no ts.net name and no HTTPS yet"
        );

        {
            let mut s = fake.status.lock().unwrap();
            s.dns_name = Some("lar.tail1.ts.net".into());
            s.https_enabled = true;
        }
        assert!(refresh.execute().await.unwrap());
        assert!(
            !refresh.execute().await.unwrap(),
            "same certificate: nothing to do"
        );
        assert_eq!(*serving.0.lock().unwrap(), ["lar.tail1.ts.net"]);
        assert_eq!(fake.calls(), ["cert lar.tail1.ts.net", "cert lar.tail1.ts.net"]);
    }
}
