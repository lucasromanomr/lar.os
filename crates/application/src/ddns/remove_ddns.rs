//! Use case: forget the DDNS setting. The name at the provider is left as it is.

use lar_domain::DomainError;

use super::DdnsDeps;

/// Use case: remove the DDNS setting and its secret.
#[derive(Debug, Clone)]
pub struct RemoveDdns {
    deps: DdnsDeps,
}

impl RemoveDdns {
    pub fn new(deps: DdnsDeps) -> Self {
        Self { deps }
    }

    pub async fn execute(&self) -> Result<(), DomainError> {
        self.deps.store.clear().await
    }
}
