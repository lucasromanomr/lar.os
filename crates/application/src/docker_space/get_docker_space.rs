use lar_domain::DomainError;
use lar_domain::docker_space::{CleanupScope, SpaceUsage, plan_cleanup};

use super::DockerSpaceDeps;
use super::installed_images::installed_images;

/// Use case: how much Docker holds, by category, and what the cleanup rules
/// would free of it.
#[derive(Debug, Clone)]
pub struct GetDockerSpace {
    deps: DockerSpaceDeps,
}

impl GetDockerSpace {
    pub fn new(deps: DockerSpaceDeps) -> Self {
        Self { deps }
    }

    pub async fn execute(&self) -> Result<SpaceUsage, DomainError> {
        let inventory = self.deps.space.inventory().await?;
        let apps = installed_images(&self.deps).await?;
        let plan = plan_cleanup(&inventory, CleanupScope::ALL, &apps);
        Ok(SpaceUsage::measure(&inventory, &plan))
    }
}

#[cfg(test)]
mod tests {
    use super::super::fakes::World;
    use super::*;

    #[tokio::test]
    async fn measures_with_the_apps_images_kept() {
        let world = World::new();
        world.install("web", "services:\n  web:\n    image: nginx:1.27\n");
        world.add_image("sha256:app", &["nginx:1.27"]);
        world.add_image("sha256:old", &["nginx:1.25"]);
        let usage = GetDockerSpace::new(world.deps()).execute().await.unwrap();
        assert_eq!(usage.images.count, 2);
        assert_eq!(usage.images.reclaimable_count, 1);
    }
}
