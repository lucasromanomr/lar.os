//! Which images a cleanup may remove.

use super::legacy::mentions_legacy;
use super::{CleanupItem, DockerContainer, DockerImage, InstalledImages, ItemKind, KeepReason};

/// Repository prefix of the images kept for rolling an update back
/// (`apps::ImageRef::rollback`).
const ROLLBACK_PREFIX: &str = "lar-rollback/";

/// `None` to remove the image, or why it stays. `staying` are the containers
/// left once the plan's own container removals are done.
pub(super) fn verdict(
    image: &DockerImage,
    staying: &[&DockerContainer],
    apps: &InstalledImages,
) -> Option<KeepReason> {
    if image.tags.iter().any(|t| t.starts_with(ROLLBACK_PREFIX)) {
        return Some(KeepReason::Rollback);
    }
    if staying.iter().any(|c| c.image_id == image.id) {
        return Some(KeepReason::InUse);
    }
    if apps.names(image) {
        return Some(KeepReason::AppImage);
    }
    if image
        .tags
        .iter()
        .chain(&image.digests)
        .any(|t| mentions_legacy(t))
    {
        return Some(KeepReason::Legacy);
    }
    None
}

pub(super) fn item(image: &DockerImage) -> CleanupItem {
    CleanupItem {
        kind: ItemKind::Image,
        id: image.id.clone(),
        name: image.label(),
        size: image.unique_size(),
    }
}
