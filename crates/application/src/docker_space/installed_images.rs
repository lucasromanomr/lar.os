//! What installed apps need kept, read from the apps records.

use lar_domain::DomainError;
use lar_domain::apps::{AppId, ComposeFile, ImagePolicy};
use lar_domain::docker_space::InstalledImages;

use super::DockerSpaceDeps;

/// Every image an installed app names (current, original, user-edited and
/// previous Compose files, and pinned digests) and every app's project.
pub(super) async fn installed_images(deps: &DockerSpaceDeps) -> Result<InstalledImages, DomainError> {
    let mut found = InstalledImages::default();
    for app in deps.apps.list().await? {
        found.projects.insert(app.id.project().to_string());
        for text in compose_files(deps, &app.id).await?.into_iter().flatten() {
            match ComposeFile::parse(&text) {
                Ok(file) => found
                    .images
                    .extend(file.images().into_iter().map(|(_, image)| image)),
                // Its containers still hold their images; only a stopped-and-removed app could lose one.
                Err(e) => tracing::warn!(app = %app.id, error = %e, "compose file not read for cleanup"),
            }
        }
        if let ImagePolicy::Pinned(pins) = deps.settings.get(&app.id).await?.image_policy {
            found.images.extend(pins.into_values());
        }
    }
    Ok(found)
}

async fn compose_files(deps: &DockerSpaceDeps, id: &AppId) -> Result<[Option<String>; 4], DomainError> {
    let f = &deps.files;
    Ok([
        f.read_compose(id).await?,
        f.read_base(id).await?,
        f.read_original(id).await?,
        f.read_previous(id).await?,
    ])
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeMap;

    use lar_domain::apps::{AppSettings, ImageRef};

    use super::super::fakes::World;
    use super::*;

    #[tokio::test]
    async fn reads_every_compose_file_and_pin() {
        let world = World::new();
        world.install("web", "services:\n  web:\n    image: nginx:1.27\n");
        world.previous("web", "services:\n  web:\n    image: nginx:1.25\n");
        world.settings(
            "web",
            AppSettings {
                image_policy: ImagePolicy::Pinned(BTreeMap::from([(
                    "web".into(),
                    ImageRef::parse("nginx:1.27@sha256:ff"),
                )])),
                ..AppSettings::default()
            },
        );
        let found = installed_images(&world.deps()).await.unwrap();
        let names: Vec<String> = found.images.iter().map(ToString::to_string).collect();
        assert_eq!(names, ["nginx:1.27", "nginx:1.25", "nginx:1.27@sha256:ff"]);
        assert!(found.owns_project("lar-web"));
    }
}
