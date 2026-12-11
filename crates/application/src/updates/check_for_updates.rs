//! Use case: ask the release feed for new versions now.

use lar_domain::DomainError;
use lar_domain::updates::{InstallOutcome, LatestReleases, UpdateError};

use super::{UpdateStatus, UpdatesDeps, status};

/// Use case: lists the releases, keeps the newest per channel and answers the status.
#[derive(Debug, Clone)]
pub struct CheckForUpdates {
    deps: UpdatesDeps,
}

impl CheckForUpdates {
    pub fn new(deps: UpdatesDeps) -> Self {
        Self { deps }
    }

    /// Refreshes the release status or records the feed failure and any retry time.
    pub async fn execute(&self) -> Result<UpdateStatus, DomainError> {
        let feed = self.deps.feed()?;
        let tracker = &self.deps.tracker;
        if super::get_install_progress::snapshot(&self.deps)
            .await?
            .is_some_and(|s| s.outcome == InstallOutcome::Running)
        {
            return Err(UpdateError::in_progress());
        }
        tracker.begin_check()?;
        match feed.releases().await {
            Ok(releases) => tracker.finish_check(
                Ok(LatestReleases::pick(releases, &self.deps.arch)),
                self.deps.clock.now(),
            ),
            Err(e) => {
                let err = if e.code() == Some("update_rate_limited") {
                    if let Some(retry_at) = e.param("retryAt") {
                        tracing::warn!(%retry_at, "update check rate limited");
                    }
                    e
                } else {
                    tracing::warn!(error = %e, "update check failed");
                    UpdateError::check_failed(e)
                };
                let code = err.code().unwrap_or("update_check_failed");
                let retry_at = err.param("retryAt").map(str::to_owned);
                tracker.finish_check(Err((code, retry_at)), self.deps.clock.now());
                return Err(err);
            }
        }
        status::read(&self.deps).await
    }
}

#[cfg(test)]
mod tests {
    use lar_domain::updates::UpdateState;

    use super::super::fakes::World;
    use super::*;

    #[tokio::test]
    async fn finds_a_newer_stable_release() {
        let world = World::new("0.1.0");
        world
            .feed
            .set(&[("v0.2.0", false), ("v0.3.0-rc.1", true), ("not-a-version", false)]);
        let s = CheckForUpdates::new(world.deps()).execute().await.unwrap();
        assert_eq!(s.latest.unwrap().version.to_string(), "0.2.0");
        assert!(s.update_available);
        assert_eq!(s.last_checked, Some(world.now()));
        assert_eq!(s.state, UpdateState::Idle);
    }

    #[tokio::test]
    async fn a_feed_failure_is_check_failed_and_shows() {
        let world = World::new("0.1.0");
        world.feed.fail();
        let check = CheckForUpdates::new(world.deps());
        assert_eq!(
            check.execute().await.unwrap_err().code(),
            Some("update_check_failed")
        );
        let s = super::super::GetUpdateStatus::new(world.deps())
            .execute()
            .await
            .unwrap();
        assert_eq!(s.state, UpdateState::Failed);
        assert_eq!(s.error_code, Some("update_check_failed"));
    }

    #[tokio::test]
    async fn the_status_keeps_a_rate_limit_and_the_last_good_release() {
        let world = World::new("0.1.0");
        world.feed.set(&[("v0.2.0", false)]);
        let check = CheckForUpdates::new(world.deps());
        let good = check.execute().await.unwrap();
        let retry_at = "2026-12-11T13:00:00Z";
        world.feed.limit(retry_at);
        let error = check.execute().await.unwrap_err();
        assert_eq!(error.code(), Some("update_rate_limited"));
        assert_eq!(error.param("retryAt"), Some(retry_at));
        let status = super::super::GetUpdateStatus::new(world.deps())
            .execute()
            .await
            .unwrap();
        assert_eq!(status.error_code, error.code());
        assert_eq!(status.retry_at.as_deref(), Some(retry_at));
        assert_eq!(status.latest, good.latest);
        assert_eq!(status.last_checked, good.last_checked);

        world.feed.set(&[]);
        let status = check.execute().await.unwrap();
        assert_eq!((status.error_code, status.retry_at), (None, None));
    }

    #[tokio::test]
    async fn off_without_a_repository() {
        let world = World::new("0.1.0");
        let err = CheckForUpdates::new(world.disabled())
            .execute()
            .await
            .unwrap_err();
        assert_eq!(err.code(), Some("updates_disabled"));
    }
}
