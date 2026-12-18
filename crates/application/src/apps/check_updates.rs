//! The daily update check: store versions for store apps, new builds for
//! images on moving tags (unless the app is pinned).

use std::collections::BTreeMap;
use std::sync::{Mutex, PoisonError};

use lar_domain::DomainError;
use lar_domain::apps::{
    AppId, AppSource, AvailableImage, ComposeFile, ImageRef, ImageTagOverride, InstalledApp, ServiceImage,
    UpdateKind, short_digest,
};

use super::image_versions::describe;
use super::update_app::current_file;
use super::{AppsRuntime, ConsentCheck, UpdateApp};

/// An app with something newer to install.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AppUpdate {
    pub app_id: AppId,
    pub current_version: Option<String>,
    /// The store's version, when it differs from the installed one.
    pub store_version: Option<String>,
    /// Images on moving tags (`latest`...) whose registry digest changed.
    pub newer_images: Vec<String>,
    /// Every service's image, with what is newer for it.
    pub services: Vec<ServiceImage>,
    /// What the updated app would ask for, and whether the user must allow it.
    pub consent: ConsentCheck,
}

/// Use case: find apps with updates. Runs once a day in the background; the
/// last answer is kept for the UI.
#[derive(Debug)]
pub struct CheckUpdates {
    rt: AppsRuntime,
    last: Mutex<Vec<AppUpdate>>,
}

impl CheckUpdates {
    /// Builds the use case with an empty last result.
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
        let file = match current_file(&self.rt, &app.id).await {
            Ok(file) => file,
            Err(DomainError::NotFound(_)) => return Ok(None),
            Err(e) => return Err(e),
        };
        let settings = self.rt.settings.get(&app.id).await?;
        let tags = &settings.overrides.image_tags;
        let file = file.with_image_tags(tags);
        let mut services = describe(&self.rt, &file, &settings.image_policy).await?;
        let store = self.store_images(app, tags);
        let mut newer_images = Vec::new();
        for (s, (_, image)) in services.iter_mut().zip(file.images()) {
            let fresh = store
                .as_ref()
                .and_then(|(version, images)| Some((version, images.as_ref()?.get(&s.service)?)))
                .filter(|(_, fresh)| **fresh != image);
            if let Some((version, fresh)) = fresh {
                // A fixed tag says the version; a moving one only the store does.
                let tag = fresh.tag.clone().filter(|_| !fresh.is_moving());
                s.available = Some(AvailableImage {
                    kind: UpdateKind::Version,
                    version: tag.or_else(|| Some(version.clone())),
                    digest: None,
                });
            } else if image.is_moving()
                && !settings.image_policy.is_pinned()
                && let Some(remote) = self.moved(&image).await
            {
                newer_images.push(image.to_string());
                s.available = Some(AvailableImage {
                    kind: UpdateKind::NewBuild,
                    version: None,
                    digest: Some(short_digest(&remote)),
                });
            }
        }
        let store_version = store.map(|(version, _)| version);
        if store_version.is_none() && newer_images.is_empty() {
            return Ok(None);
        }
        Ok(Some(AppUpdate {
            app_id: app.id.clone(),
            current_version: app.version.clone(),
            store_version,
            newer_images,
            services,
            consent: self.consent(&app.id).await,
        }))
    }

    /// The update's consent check; when it cannot be worked out, the update
    /// itself will fail and say why, so nothing is asked here.
    async fn consent(&self, id: &AppId) -> ConsentCheck {
        UpdateApp::new(self.rt.clone())
            .consent(id)
            .await
            .unwrap_or_else(|e| {
                tracing::warn!(app = %id, error = %e, "update permissions unknown");
                ConsentCheck {
                    permissions: lar_domain::apps::Permissions::default(),
                    needed: false,
                }
            })
    }

    /// The store's version, when newer, and the images its file names by service.
    fn store_images(
        &self,
        app: &InstalledApp,
        tags: &[ImageTagOverride],
    ) -> Option<(String, Option<BTreeMap<String, ImageRef>>)> {
        let AppSource::Store { store_id } = &app.source else {
            return None;
        };
        let store = AppId::parse(store_id)
            .and_then(|id| self.rt.store_app(&id))
            .ok()?;
        if Some(&store.version) == app.version.as_ref() {
            return None;
        }
        let render = self.rt.defaults.store_render(&app.id, BTreeMap::new());
        let images = ComposeFile::render(&store.compose, &render)
            .ok()
            .map(|f| f.with_image_tags(tags).images().into_iter().collect());
        Some((store.version.clone(), images))
    }

    /// The registry's digest for this moving tag, when it is not the local build.
    async fn moved(&self, image: &ImageRef) -> Option<String> {
        let remote = match self.rt.images.remote_digest(image).await {
            Ok(d) => d,
            Err(e) => {
                tracing::debug!(%image, error = %e, "registry digest unavailable");
                return None;
            }
        };
        let local = self.rt.images.local_image(image).await.ok().flatten()?;
        let built_here = local.repo_digests.is_empty();
        (!built_here && !local.repo_digests.iter().any(|d| d.ends_with(&remote))).then_some(remote)
    }
}

#[cfg(test)]
mod tests {
    use lar_domain::apps::{AppSettings, ImagePolicy};

    use super::super::fakes::{World, installed_store_app, store_app};
    use super::*;

    fn kinds(update: &AppUpdate) -> Vec<(&str, Option<UpdateKind>, Option<&str>)> {
        update
            .services
            .iter()
            .map(|s| {
                let a = s.available.as_ref();
                (
                    s.service.as_str(),
                    a.map(|a| a.kind),
                    a.and_then(|a| a.version.as_deref().or(a.digest.as_deref())),
                )
            })
            .collect()
    }

    #[tokio::test]
    async fn finds_store_versions_and_new_builds() {
        let world = World::new(vec![store_app("web", "services:\n  web:\n    image: nginx:2\n")]);
        world.install(
            installed_store_app("web"),
            "services:\n  web:\n    image: nginx:1\n  cache:\n    image: redis\n",
        );
        world.digests("redis", "repo@sha256:old", "sha256:new0123456789");
        let check = CheckUpdates::new(world.runtime());
        let found = check.execute().await.unwrap();
        assert_eq!(found.len(), 1);
        let update = &found[0];
        assert_eq!(update.current_version.as_deref(), Some("1"));
        assert_eq!(update.store_version.as_deref(), Some("2.0"));
        assert_eq!(update.newer_images, ["redis"]);
        assert_eq!(
            kinds(update),
            [
                ("web", Some(UpdateKind::Version), Some("2")),
                ("cache", Some(UpdateKind::NewBuild), Some("sha256:new01234")),
            ]
        );
        assert_eq!(check.last(), found);

        world.digests("redis", "repo@sha256:new0123456789", "sha256:new0123456789");
        world.set_version("web", "2.0");
        assert!(check.execute().await.unwrap().is_empty());
    }

    #[tokio::test]
    async fn pinned_apps_are_not_offered_new_builds() {
        let world = World::new(vec![]);
        world.install(
            installed_store_app("web"),
            "services:\n  web:\n    image: nginx:latest\n",
        );
        world.digests("nginx:latest", "nginx@sha256:old", "sha256:new");
        let check = CheckUpdates::new(world.runtime());
        assert_eq!(check.execute().await.unwrap().len(), 1);
        let pinned = AppSettings {
            image_policy: ImagePolicy::Pinned(
                [("web".to_owned(), ImageRef::parse("nginx:latest@sha256:old"))].into(),
            ),
            ..AppSettings::default()
        };
        world.set_settings("web", pinned);
        assert!(check.execute().await.unwrap().is_empty());
    }
}
