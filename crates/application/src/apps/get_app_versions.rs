//! Shows which build each service of an app runs, and what the last update
//! check found newer for it.

use std::sync::Arc;

use lar_domain::DomainError;
use lar_domain::apps::{AppId, ServiceImage};

use super::image_versions::describe;
use super::update_app::current_file;
use super::{AppsRuntime, CheckUpdates};

/// An app's images as they run now.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AppVersions {
    /// Whether the app runs pinned builds instead of following its tags.
    pub pinned: bool,
    pub services: Vec<ServiceImage>,
}

/// Use case: the running version of each image of an app.
#[derive(Debug, Clone)]
pub struct GetAppVersions {
    rt: AppsRuntime,
    check: Arc<CheckUpdates>,
}

impl GetAppVersions {
    /// Builds the use case on the shared update check.
    pub fn new(rt: AppsRuntime, check: Arc<CheckUpdates>) -> Self {
        Self { rt, check }
    }

    /// Reads the images from Docker now; what is newer comes from the last check.
    pub async fn execute(&self, id: &AppId) -> Result<AppVersions, DomainError> {
        super::require(self.rt.repo.as_ref(), id).await?;
        let base = current_file(&self.rt, id).await?;
        let settings = self.rt.settings.get(id).await?;
        let tagged = base.with_image_tags(&settings.overrides.image_tags);
        let mut services = describe(&self.rt, &tagged, &settings.image_policy).await?;
        let found = self.check.last().into_iter().find(|u| &u.app_id == id);
        for s in &mut services {
            s.available = found
                .iter()
                .flat_map(|u| &u.services)
                .find(|f| f.service == s.service && f.image == s.image && f.tag == s.tag)
                .and_then(|f| f.available.clone());
        }
        Ok(AppVersions {
            pinned: settings.image_policy.is_pinned(),
            services,
        })
    }
}

#[cfg(test)]
mod tests {
    use lar_domain::apps::UpdateKind;

    use super::super::fakes::{World, installed_store_app};
    use super::*;

    #[tokio::test]
    async fn shows_the_running_build_and_a_new_one() {
        let world = World::new(vec![]);
        world.install(
            installed_store_app("web"),
            "services:\n  web:\n    image: nginx:latest\n  db:\n    image: postgres:16\n",
        );
        world.digests("nginx:latest", "nginx@sha256:0123456789", "sha256:abcdef0123");
        world.label("postgres:16", "16.4");
        let check = Arc::new(CheckUpdates::new(world.runtime()));
        let get = GetAppVersions::new(world.runtime(), check.clone());
        let id = AppId::parse("web").unwrap();
        let before = get.execute(&id).await.unwrap();
        assert!(!before.pinned);
        let versions: Vec<&str> = before
            .services
            .iter()
            .map(|s| s.current_version.as_str())
            .collect();
        assert_eq!(versions, ["sha256:01234567", "16.4"]);
        assert!(before.services.iter().all(|s| s.available.is_none()));

        check.execute().await.unwrap();
        let after = get.execute(&id).await.unwrap();
        let new = after.services[0].available.clone().unwrap();
        assert_eq!(new.kind, UpdateKind::NewBuild);
        assert_eq!(new.digest.as_deref(), Some("sha256:abcdef01"));
        assert_eq!(after.services[1].available, None);
    }

    #[tokio::test]
    async fn unknown_apps_are_not_found() {
        let world = World::new(vec![]);
        let get = GetAppVersions::new(world.runtime(), Arc::new(CheckUpdates::new(world.runtime())));
        let ghost = AppId::parse("ghost").unwrap();
        assert!(matches!(get.execute(&ghost).await, Err(DomainError::NotFound(_))));
    }
}
