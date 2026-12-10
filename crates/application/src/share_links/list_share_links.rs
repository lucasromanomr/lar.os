use std::sync::Arc;

use lar_domain::DomainError;
use lar_domain::auth::Clock;
use lar_domain::share_links::{ShareLink, ShareLinkRepository};

/// One saved link and whether it still opens for new visitors.
#[derive(Debug, Clone)]
pub struct ListedShareLink {
    pub link: ShareLink,
    /// Not expired and with downloads left.
    pub active: bool,
}

/// Use case: every link of the owner, newest first.
#[derive(Clone)]
pub struct ListShareLinks {
    repo: Arc<dyn ShareLinkRepository>,
    clock: Arc<dyn Clock>,
}

impl std::fmt::Debug for ListShareLinks {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("ListShareLinks").finish_non_exhaustive()
    }
}

impl ListShareLinks {
    /// Wires the use case to the link store and the clock.
    pub fn new(repo: Arc<dyn ShareLinkRepository>, clock: Arc<dyn Clock>) -> Self {
        Self { repo, clock }
    }

    /// The saved links, expired and used-up ones included and marked.
    pub async fn execute(&self) -> Result<Vec<ListedShareLink>, DomainError> {
        let now = self.clock.now();
        let links = self.repo.list().await?;
        Ok(links
            .into_iter()
            .map(|link| ListedShareLink {
                active: link.is_active(now),
                link,
            })
            .collect())
    }
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use super::*;
    use crate::share_links::fakes::Fakes;

    #[tokio::test]
    async fn marks_expired_links_inactive() {
        let f = Fakes::default();
        f.link("a.txt", None, Some(60)).await;
        f.link("Photos", None, None).await;
        f.clock.advance(Duration::from_secs(61));
        let listed = ListShareLinks::new(f.repo.clone(), f.clock.clone())
            .execute()
            .await
            .unwrap();
        let summary: Vec<_> = listed.iter().map(|l| (l.link.path.as_str(), l.active)).collect();
        assert_eq!(summary, [("Photos", true), ("a.txt", false)]);
    }
}
