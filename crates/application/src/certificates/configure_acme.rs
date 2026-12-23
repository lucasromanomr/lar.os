//! Use case: save the domain setup for Let's Encrypt.

use std::sync::Arc;

use lar_domain::DomainError;
use lar_domain::certificates::{AcmeSettings, AcmeSettingsStore, ChallengeMethod};
use lar_domain::cloudflare::{CloudflareCredential, CredentialKind};

/// Use case: save the owner's domain and how to prove it. DNS-01 needs the
/// Cloudflare token first, so the next issuance cannot fail for lack of it.
#[derive(Clone)]
pub struct ConfigureAcme {
    store: Arc<dyn AcmeSettingsStore>,
    credential: Arc<dyn CloudflareCredential>,
}

impl std::fmt::Debug for ConfigureAcme {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("ConfigureAcme").finish_non_exhaustive()
    }
}

impl ConfigureAcme {
    pub fn new(store: Arc<dyn AcmeSettingsStore>, credential: Arc<dyn CloudflareCredential>) -> Self {
        Self { store, credential }
    }

    pub async fn execute(&self, settings: AcmeSettings) -> Result<AcmeSettings, DomainError> {
        if settings.method == ChallengeMethod::Dns01
            && self.credential.status().await?.kind == CredentialKind::None
        {
            return Err(DomainError::Invalid(
                "save a Cloudflare API token before choosing the DNS check".into(),
            ));
        }
        self.store.save(&settings).await?;
        Ok(settings)
    }
}

#[cfg(test)]
mod tests {
    use lar_domain::certificates::ApiToken;
    use lar_domain::gateway::Hostname;

    use super::super::fake::Fakes;
    use super::*;

    fn settings(method: ChallengeMethod) -> AcmeSettings {
        AcmeSettings::new(Hostname::parse("home.example.com").unwrap(), "", false, method).unwrap()
    }

    #[tokio::test]
    async fn dns01_needs_a_token() {
        let f = Fakes::default();
        let configure = ConfigureAcme::new(f.acme_store.clone(), f.acme_store.clone());
        assert!(matches!(
            configure.execute(settings(ChallengeMethod::Dns01)).await,
            Err(DomainError::Invalid(_))
        ));
        configure
            .execute(settings(ChallengeMethod::Http01))
            .await
            .unwrap();
        f.acme_store
            .replace_key(&ApiToken::parse("abcdefghijklmnopqrstuvwxyz").unwrap())
            .await
            .unwrap();
        configure.execute(settings(ChallengeMethod::Dns01)).await.unwrap();
        assert_eq!(
            f.acme_store.load().await.unwrap().unwrap().method,
            ChallengeMethod::Dns01
        );
    }
}
