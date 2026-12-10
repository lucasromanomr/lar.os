use lar_domain::DomainError;
use lar_domain::shares::{SambaStatus, Share};

use super::SharesCoordinator;

/// Every share and how Samba is doing.
#[derive(Debug, Clone)]
pub struct SharesOverview {
    pub shares: Vec<Share>,
    pub status: SambaStatus,
    /// LarOS's include file, for the `include =` line the user may need to add.
    pub config_path: String,
}

/// Use case: list the shares with Samba's status.
#[derive(Debug, Clone)]
pub struct ListShares {
    shares: SharesCoordinator,
}

impl ListShares {
    pub fn new(shares: SharesCoordinator) -> Self {
        Self { shares }
    }

    pub async fn execute(&self) -> Result<SharesOverview, DomainError> {
        Ok(SharesOverview {
            shares: self.shares.store().list().await?,
            status: self.shares.status().await,
            config_path: self.shares.config_path().to_owned(),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::super::fakes::World;
    use super::*;

    #[tokio::test]
    async fn without_samba_lists_and_says_not_installed() {
        let world = World::without_samba();
        world.add_share("Media", "Media", &["lucas"]);
        let overview = ListShares::new(world.coordinator()).execute().await.unwrap();
        assert_eq!(overview.shares.len(), 1);
        assert_eq!(overview.status, SambaStatus::default());
        assert_eq!(overview.config_path, "/etc/samba/lar.conf");
    }

    #[tokio::test]
    async fn reports_a_missing_include() {
        let world = World::new();
        world.config.set_included(false);
        let overview = ListShares::new(world.coordinator()).execute().await.unwrap();
        assert_eq!(
            overview.status,
            SambaStatus {
                installed: true,
                running: true,
                needs_include: true
            }
        );
    }
}
