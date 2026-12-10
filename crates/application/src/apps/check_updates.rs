use std::sync::{Mutex, PoisonError};

use lar_domain::DomainError;
use lar_domain::apps::{AppId, AppSource, ImageRef, InstalledApp};

use super::AppsRuntime;
use super::update_app::current_file;

/// An app with something newer to install.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AppUpdate {
    pub app_id: AppId,
    pub current_version: Option<String>,
    /// The store's version, when it differs from the installed one.
    pub store_version: Option<String>,
    /// Images on moving tags (`latest`...) whose registry digest changed.
    pub newer_images: Vec<String>,
}

/// Use case: find apps with updates. Runs once a day in the background; the
/// last answer is kept for the UI.
#[derive(Debug)]
pub struct CheckUpdates {
    rt: AppsRuntime,
    last: Mutex<Vec<AppUpdate>>,
}

impl CheckUpdates {
    pub fn new(rt: AppsRuntime) -> Self {
        Self {
            rt,
            last: Mutex::default(),
        }
    }

    /// The result of the last check.
    pub fn last(&self) -> Vec<AppUpdate> {
        self.last.lock().unwrap_or_else(PoisonError::into_inner).clone()
    }

    /// Checks every app now. A registry that cannot be reached only skips that image.
    pub async fn execute(&self) -> Result<Vec<AppUpdate>, DomainError> {
        let mut found = Vec::new();
        for app in self.rt.repo.list().await? {
            if let Some(update) = self.check(&app).await? {
                found.push(update);
            }
        }
        *self.last.lock().unwrap_or_else(PoisonError::into_inner) = found.clone();
        Ok(found)
    }

    async fn check(&self, app: &InstalledApp) -> Result<Option<AppUpdate>, DomainError> {
        let store_version = match &app.source {
            AppSource::Store { store_id } => AppId::parse(store_id)
                .and_then(|id| self.rt.store_app(&id))
                .ok()
                .map(|s| s.version.clone())
                .filter(|v| Some(v) != app.version.as_ref()),
            _ => None,
        };
        let mut newer_images = Vec::new();
        let file = match current_file(&self.rt, &app.id).await {
            Ok(file) => file,
            Err(DomainError::NotFound(_)) => return Ok(None),
            Err(e) => return Err(e),
        };
        for (_, image) in file.images().into_iter().filter(|(_, i)| i.is_moving()) {
            if self.moved(&image).await {
                newer_images.push(image.to_string());
            }
        }
        Ok(
            (store_version.is_some() || !newer_images.is_empty()).then(|| AppUpdate {
                app_id: app.id.clone(),
                current_version: app.version.clone(),
                store_version,
                newer_images,
            }),
        )
    }

    /// Whether the registry now serves another image for this moving tag.
    async fn moved(&self, image: &ImageRef) -> bool {
        let remote = match self.rt.images.remote_digest(image).await {
            Ok(d) => d,
            Err(e) => {
                tracing::debug!(%image, error = %e, "registry digest unavailable");
                return false;
            }
        };
        match self.rt.images.local_digests(image).await {
            Ok(local) => !local.is_empty() && !local.iter().any(|d| d.ends_with(&remote)),
            Err(_) => false,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::super::fakes::{World, installed_store_app, store_app};
    use super::*;

    #[tokio::test]
    async fn finds_store_versions_and_moved_tags() {
        let world = World::new(vec![store_app("web", "services:\n  web:\n    image: nginx:2\n")]);
        world.install(
            installed_store_app("web"),
            "services:\n  web:\n    image: nginx:1\n  cache:\n    image: redis\n",
        );
        world.digests("redis", "repo@sha256:old", "sha256:new");
        let check = CheckUpdates::new(world.runtime());
        let found = check.execute().await.unwrap();
        assert_eq!(
            found,
            [AppUpdate {
                app_id: AppId::parse("web").unwrap(),
                current_version: Some("1".into()),
                store_version: Some("2.0".into()),
                newer_images: vec!["redis".into()],
            }]
        );
        assert_eq!(check.last(), found);

        world.digests("redis", "repo@sha256:new", "sha256:new");
        world.set_version("web", "2.0");
        assert!(check.execute().await.unwrap().is_empty());
    }
}
