use lar_domain::DomainError;
use lar_domain::docker_space::{CleanupPlan, CleanupScope, plan_cleanup};

use super::DockerSpaceDeps;
use super::installed_images::installed_images;

/// Use case: what a cleanup of `scope` would remove and keep, removing nothing.
#[derive(Debug, Clone)]
pub struct PreviewCleanup {
    deps: DockerSpaceDeps,
}

impl PreviewCleanup {
    pub fn new(deps: DockerSpaceDeps) -> Self {
        Self { deps }
    }

    /// `docker_cleanup_empty` when no category is chosen.
    pub async fn execute(&self, scope: CleanupScope) -> Result<CleanupPlan, DomainError> {
        let scope = scope.checked()?;
        let inventory = self.deps.space.inventory().await?;
        let apps = installed_images(&self.deps).await?;
        Ok(plan_cleanup(&inventory, scope, &apps))
    }
}

#[cfg(test)]
mod tests {
    use super::super::fakes::World;
    use super::*;

    #[tokio::test]
    async fn previews_without_removing() {
        let world = World::new();
        world.add_image("sha256:old", &["nginx:1.25"]);
        let plan = PreviewCleanup::new(world.deps())
            .execute(CleanupScope::IMAGES)
            .await
            .unwrap();
        assert_eq!(plan.remove.len(), 1);
        assert!(world.removed().is_empty());
        let empty = PreviewCleanup::new(world.deps())
            .execute(CleanupScope::default())
            .await;
        assert_eq!(empty.unwrap_err().code(), Some("docker_cleanup_empty"));
    }
}
