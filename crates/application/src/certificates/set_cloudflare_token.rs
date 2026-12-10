//! Use case: check and store the Cloudflare API token.

use std::sync::Arc;

use lar_domain::DomainError;
use lar_domain::certificates::{AcmeSettingsStore, ApiToken, DnsProvider};

/// Use case: check a Cloudflare API token against Cloudflare, then keep it.
#[derive(Clone)]
pub struct SetCloudflareToken {
    dns: Arc<dyn DnsProvider>,
    store: Arc<dyn AcmeSettingsStore>,
}

impl std::fmt::Debug for SetCloudflareToken {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("SetCloudflareToken").finish_non_exhaustive()
    }
}

impl SetCloudflareToken {
    pub fn new(dns: Arc<dyn DnsProvider>, store: Arc<dyn AcmeSettingsStore>) -> Self {
        Self { dns, store }
    }

    pub async fn execute(&self, token: ApiToken) -> Result<(), DomainError> {
        self.dns.verify(&token).await?;
        self.store.save_cloudflare_token(&token).await
    }
}

#[cfg(test)]
mod tests {
    use super::super::fake::Fakes;
    use super::*;

    #[tokio::test]
    async fn refused_tokens_are_not_saved() {
        let f = Fakes::default();
        let set = SetCloudflareToken::new(f.dns.clone(), f.acme_store.clone());
        let bad = ApiToken::parse("rejected-token-xxxxxxxxxxxx").unwrap();
        assert!(set.execute(bad).await.is_err());
        assert!(f.acme_store.load_cloudflare_token().await.unwrap().is_none());
        let good = ApiToken::parse("abcdefghijklmnopqrstuvwxyz").unwrap();
        set.execute(good.clone()).await.unwrap();
        assert_eq!(f.acme_store.load_cloudflare_token().await.unwrap(), Some(good));
    }
}
