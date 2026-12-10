use lar_domain::DomainError;
use lar_domain::docker_space::{CleanupReport, CleanupScope, plan_cleanup};

use super::DockerSpaceDeps;
use super::carry_out::carry_out;
use super::installed_images::installed_images;

/// Use case: remove what a cleanup of `scope` may remove.
///
/// Plans again from Docker's state now rather than trusting an earlier
/// preview, so anything that started being used since is kept.
#[derive(Debug, Clone)]
pub struct CleanDockerSpace {
    deps: DockerSpaceDeps,
}

impl CleanDockerSpace {
    pub fn new(deps: DockerSpaceDeps) -> Self {
        Self { deps }
    }

    /// `docker_cleanup_empty` without a category; `docker_cleanup_running`
    /// while another cleanup runs.
    pub async fn execute(&self, scope: CleanupScope) -> Result<CleanupReport, DomainError> {
        let scope = scope.checked()?;
        let Some(_held) = self.deps.running.try_hold() else {
            return Err(DomainError::conflict(
                "docker_cleanup_running",
                "a Docker cleanup is already running",
            ));
        };
        let inventory = self.deps.space.inventory().await?;
        let apps = installed_images(&self.deps).await?;
        let plan = plan_cleanup(&inventory, scope, &apps);
        tracing::info!(
            ?scope,
            items = plan.remove.len(),
            bytes = plan.reclaimable(),
            "docker cleanup started"
        );
        Ok(carry_out(self.deps.space.as_ref(), &inventory, plan).await)
    }
}

#[cfg(test)]
mod tests {
    use super::super::fakes::World;
    use super::*;

    #[tokio::test]
    async fn removes_only_what_the_rules_allow() {
        let world = World::new();
        world.install("web", "services:\n  web:\n    image: nginx:1.27\n");
        world.add_image("sha256:app", &["nginx:1.27"]);
        world.add_image("sha256:old", &["nginx:1.25"]);
        world.add_image("sha256:rb", &["lar-rollback/web-web:prev"]);
        let report = CleanDockerSpace::new(world.deps())
            .execute(CleanupScope::ALL)
            .await
            .unwrap();
        assert_eq!(world.removed(), ["image sha256:old"]);
        assert_eq!(report.removed.len(), 1);
        assert_eq!(report.freed, 60);
    }

    #[tokio::test]
    async fn a_refused_item_is_reported_and_the_rest_goes_on() {
        let world = World::new();
        world.add_image("sha256:a", &["a:1"]);
        world.add_image("sha256:refuse", &["b:1"]);
        world.add_image("sha256:c", &["c:1"]);
        let report = CleanDockerSpace::new(world.deps())
            .execute(CleanupScope::IMAGES)
            .await
            .unwrap();
        assert_eq!(world.removed(), ["image sha256:a", "image sha256:c"]);
        assert_eq!(report.failed.len(), 1);
        assert_eq!(report.failed[0].item.id, "sha256:refuse");
    }

    #[tokio::test]
    async fn one_cleanup_at_a_time() {
        let world = World::new();
        let deps = world.deps();
        let _busy = deps.running.try_hold().unwrap();
        let e = CleanDockerSpace::new(deps.clone())
            .execute(CleanupScope::IMAGES)
            .await
            .unwrap_err();
        assert_eq!(e.code(), Some("docker_cleanup_running"));
    }
}
