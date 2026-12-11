//! Use case: save the DDNS setting and try it at once, so the screen shows whether it works.

use lar_domain::DomainError;
use lar_domain::ddns::{DdnsConfig, DdnsProvider};

use super::{DdnsDeps, DdnsOverview, GetDdns, SyncDdns};

/// What the form sends. An empty `secret` keeps the saved one, so the screen never needs to
/// show it again; it only works while the provider stays the same.
#[derive(Clone, PartialEq, Eq)]
pub struct DdnsInput {
    pub provider: String,
    pub hostname: String,
    pub secret: String,
    pub enabled: bool,
}

impl std::fmt::Debug for DdnsInput {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("DdnsInput")
            .field("provider", &self.provider)
            .field("hostname", &self.hostname)
            .finish_non_exhaustive()
    }
}

/// Use case: validate, save, then update the name right away.
#[derive(Debug, Clone)]
pub struct SaveDdns {
    deps: DdnsDeps,
}

impl SaveDdns {
    pub fn new(deps: DdnsDeps) -> Self {
        Self { deps }
    }

    pub async fn execute(&self, input: DdnsInput) -> Result<DdnsOverview, DomainError> {
        let provider = DdnsProvider::parse(&input.provider)?;
        let secret = if input.secret.trim().is_empty() {
            match self.deps.store.get().await? {
                Some((saved, _)) if saved.provider == provider => saved.secret,
                _ => String::new(),
            }
        } else {
            input.secret
        };
        let config = DdnsConfig::new(provider, &input.hostname, &secret, input.enabled)?;
        self.deps.store.save(&config).await?;
        SyncDdns::new(self.deps.clone()).execute(true).await?;
        GetDdns::new(self.deps.clone())
            .execute()
            .await?
            .ok_or(DomainError::Unavailable("the DDNS setting"))
    }
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]

    use super::super::fakes::World;
    use super::*;

    fn input(secret: &str) -> DdnsInput {
        DdnsInput {
            provider: "duckdns".into(),
            hostname: "casa".into(),
            secret: secret.into(),
            enabled: true,
        }
    }

    #[tokio::test]
    async fn saves_and_updates_at_once() {
        let w = World::new();
        let o = SaveDdns::new(w.deps()).execute(input("tok")).await.unwrap();
        assert_eq!(o.full_name, "casa.duckdns.org");
        assert_eq!(o.status.ip, Some(w.ip()));
        assert_eq!(w.updates(), 1);
    }

    #[tokio::test]
    async fn an_empty_secret_keeps_the_saved_one() {
        let w = World::new();
        let save = SaveDdns::new(w.deps());
        save.execute(input("tok")).await.unwrap();
        save.execute(DdnsInput {
            hostname: "outra".into(),
            ..input("")
        })
        .await
        .unwrap();
        assert_eq!(w.saved().unwrap().secret, "tok");
        let other = DdnsInput {
            provider: "cloudflare".into(),
            hostname: "a.example.com".into(),
            ..input("")
        };
        assert_eq!(
            save.execute(other).await.unwrap_err().code(),
            Some("ddns_secret_invalid")
        );
    }
}
