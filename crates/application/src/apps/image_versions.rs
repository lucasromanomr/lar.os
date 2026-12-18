//! Steps shared by the use cases that show, check or pin an app's image
//! builds: what each service runs, and the exact builds to pin.

use std::collections::BTreeMap;

use lar_domain::DomainError;
use lar_domain::apps::{AppSource, ComposeFile, ImagePolicy, ImageRef, LocalImage, ServiceImage};

use super::install_store_app::check_downloaded_images;
use super::{AppsRuntime, JobHandle};

/// Fetch missing images before replacing the running Compose file. Store
/// apps follow the same architecture checks as their initial installation.
pub(super) async fn prepare_tags(
    rt: &AppsRuntime,
    job: &JobHandle,
    tagged: &ComposeFile,
    source: &AppSource,
) -> Result<(), DomainError> {
    rt.pull_missing(job, tagged).await.map_err(|error| {
        DomainError::conflict(
            "app_image_tag_pull_failed",
            format!("could not download the selected image: {error}"),
        )
    })?;
    if matches!(source, AppSource::Store { .. }) {
        check_downloaded_images(rt, tagged).await?;
    }
    Ok(())
}

/// What Docker knows about `image`; `None` when it is missing or Docker is down.
async fn inspect(rt: &AppsRuntime, image: &ImageRef) -> Result<Option<LocalImage>, DomainError> {
    match rt.images.local_image(image).await {
        Err(DomainError::Unavailable(_)) => Ok(None),
        other => other,
    }
}

/// The build each service of `base` runs, with `policy`'s pins applied.
pub(super) async fn describe(
    rt: &AppsRuntime,
    base: &ComposeFile,
    policy: &ImagePolicy,
) -> Result<Vec<ServiceImage>, DomainError> {
    let mut services = Vec::new();
    for (service, image) in base.images() {
        let pin = policy.pin_for(&service, &image);
        let local = inspect(rt, pin.unwrap_or(&image)).await?;
        services.push(ServiceImage::running(
            &service,
            &image,
            local.as_ref(),
            pin.is_some(),
        ));
    }
    Ok(services)
}

/// Pins every service of `base` to the build its tag points to on this
/// machine. Services already on a digest, or whose image was built here and
/// has no registry digest, are left out.
// shortcut: the local tag is the build that runs, because update and reconfigure
// jobs pull and recreate the containers right after.
pub(super) async fn pins_for(
    rt: &AppsRuntime,
    base: &ComposeFile,
) -> Result<BTreeMap<String, ImageRef>, DomainError> {
    let mut pins = BTreeMap::new();
    for (service, image) in base.images().into_iter().filter(|(_, i)| i.digest.is_none()) {
        let Some(digest) = inspect(rt, &image)
            .await?
            .and_then(|l| l.digest(&image.repository))
        else {
            tracing::info!(%image, "no registry digest: the image cannot be pinned");
            continue;
        };
        pins.insert(
            service,
            ImageRef {
                digest: Some(digest),
                ..image
            },
        );
    }
    Ok(pins)
}

/// `policy` with fresh pins for `base` when it is pinned; following stays as is.
pub(super) async fn repin(
    rt: &AppsRuntime,
    base: &ComposeFile,
    policy: &ImagePolicy,
) -> Result<ImagePolicy, DomainError> {
    Ok(match policy {
        ImagePolicy::Follow => ImagePolicy::Follow,
        ImagePolicy::Pinned(_) => ImagePolicy::Pinned(pins_for(rt, base).await?),
    })
}
