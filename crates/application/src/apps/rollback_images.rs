//! Save and restore moving image references across app updates.

use std::collections::BTreeMap;

use lar_domain::DomainError;
use lar_domain::apps::{AppId, ComposeFile, ImageRef, JobLogLevel};

use super::{AppsRuntime, JobHandle};

/// Names every image `file` runs `lar-rollback/<app>-<service>:prev`, so an
/// update that moves a tag cannot lose the image it replaced.
pub(super) async fn keep_current_images(
    rt: &AppsRuntime,
    id: &AppId,
    file: &ComposeFile,
) -> Result<(), DomainError> {
    for (service, image) in file.images() {
        if image.digest.is_none() && rt.images.exists(&image).await? {
            rt.images.tag(&image, &ImageRef::rollback(id, &service)).await?;
        }
    }
    Ok(())
}

/// Brings back `previous`: its images get their names back from the rollback
/// tags, then the app starts from that file again.
pub(super) async fn restore(
    rt: &AppsRuntime,
    job: &JobHandle,
    previous: &ComposeFile,
    backed_up: &ComposeFile,
) -> Result<(), DomainError> {
    let id = job.app();
    let settings = rt.settings.get(id).await?;
    previous.check_image_tags(&settings.overrides.image_tags)?;
    let tagged = previous.with_image_tags(&settings.overrides.image_tags);
    // Only put an alias back on the reference it came from. For a tag
    // chosen after an update, keep that choice and use its own image.
    if *tagged != *backed_up {
        rt.pull_missing(job, &tagged).await?;
    }
    let saved: BTreeMap<_, _> = backed_up.images().into_iter().collect();
    for (service, image) in tagged.images() {
        if image.digest.is_some() || saved.get(&service) != Some(&image) {
            continue;
        }
        let kept = ImageRef::rollback(id, &service);
        if rt.images.exists(&kept).await? {
            job.log(JobLogLevel::Info, &format!("Bringing back {image}"));
            rt.images.tag(&kept, &image).await?;
        }
    }
    rt.start(job, previous).await
}
