use std::sync::Arc;
use std::time::SystemTime;

use lar_domain::DomainError;
use lar_domain::docker_space::{AutoCleanStore, CleanupReport, CleanupScope};

use super::CleanDockerSpace;

/// Use case: the weekly cleanup of unused images, asked often by a background
/// loop and acting only when it is on and a week has passed.
#[derive(Clone)]
pub struct RunAutoClean {
    store: Arc<dyn AutoCleanStore>,
    clean: CleanDockerSpace,
}

impl std::fmt::Debug for RunAutoClean {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("RunAutoClean").finish_non_exhaustive()
    }
}

impl RunAutoClean {
    pub fn new(store: Arc<dyn AutoCleanStore>, clean: CleanDockerSpace) -> Self {
        Self { store, clean }
    }

    /// The cleanup's report, or `None` when it was not due. A failure is not
    /// recorded as a run, so the next call tries again.
    pub async fn execute(&self, now: SystemTime) -> Result<Option<CleanupReport>, DomainError> {
        if !self.store.get().await?.is_due(now) {
            return Ok(None);
        }
        tracing::info!("weekly docker cleanup of unused images");
        let report = self.clean.execute(CleanupScope::IMAGES).await?;
        self.store.record_run(now).await?;
        Ok(Some(report))
    }
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use lar_domain::docker_space::AUTO_CLEAN_EVERY;

    use super::super::fakes::{MemoryAutoClean, World};
    use super::*;

    #[tokio::test]
    async fn runs_weekly_and_only_images() {
        let world = World::new();
        world.add_image("sha256:old", &["nginx:1.25"]);
        world.add_volume("scratch");
        let store = Arc::new(MemoryAutoClean::default());
        let run = RunAutoClean::new(store.clone(), CleanDockerSpace::new(world.deps()));
        let now = SystemTime::UNIX_EPOCH + Duration::from_secs(1_000_000_000);
        assert!(run.execute(now).await.unwrap().is_none(), "off by default");

        store.set_enabled(true).await.unwrap();
        assert!(run.execute(now).await.unwrap().is_some());
        assert_eq!(world.removed(), ["image sha256:old"]);
        assert_eq!(store.get().await.unwrap().last_run, Some(now));
        assert!(
            run.execute(now + Duration::from_secs(3600))
                .await
                .unwrap()
                .is_none()
        );
        assert!(run.execute(now + AUTO_CLEAN_EVERY).await.unwrap().is_some());
    }
}
