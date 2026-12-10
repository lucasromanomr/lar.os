use std::sync::Arc;

use lar_domain::DomainError;
use lar_domain::remote_mounts::{Host, ShareBrowser, ShareKind};

/// Use case: list what a host shares, to help fill in the form.
#[derive(Clone)]
pub struct DiscoverShares {
    browser: Arc<dyn ShareBrowser>,
}

impl std::fmt::Debug for DiscoverShares {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("DiscoverShares").finish_non_exhaustive()
    }
}

impl DiscoverShares {
    pub fn new(browser: Arc<dyn ShareBrowser>) -> Self {
        Self { browser }
    }

    /// Share names (SMB) or export paths (NFS) of `host`, sorted, no duplicates.
    pub async fn execute(&self, kind: ShareKind, host: &str) -> Result<Vec<String>, DomainError> {
        let host = Host::parse(host)?;
        let mut shares = self.browser.browse(kind, &host).await?;
        shares.sort();
        shares.dedup();
        Ok(shares)
    }
}

#[cfg(test)]
mod tests {
    use async_trait::async_trait;

    use super::*;

    struct Browser;

    #[async_trait]
    impl ShareBrowser for Browser {
        async fn browse(&self, kind: ShareKind, host: &Host) -> Result<Vec<String>, DomainError> {
            Ok(vec![
                format!("{kind}-{host}-b"),
                format!("{kind}-{host}-a"),
                format!("{kind}-{host}-a"),
            ])
        }
    }

    #[tokio::test]
    async fn sorts_and_validates_the_host() {
        let uc = DiscoverShares::new(Arc::new(Browser));
        assert_eq!(
            uc.execute(ShareKind::Smb, "nas").await.unwrap(),
            ["smb-nas-a", "smb-nas-b"]
        );
        assert!(matches!(
            uc.execute(ShareKind::Smb, "-L x").await,
            Err(DomainError::Invalid(_))
        ));
    }
}
