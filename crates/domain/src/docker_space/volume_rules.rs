//! Which volumes a cleanup may remove. The most careful rules: a volume holds
//! data, so anything not clearly abandoned stays.

use std::collections::BTreeSet;

use super::legacy::is_legacy_volume;
use super::{CleanupItem, DockerContainer, DockerVolume, InstalledImages, ItemKind, KeepReason};

/// `None` to remove the volume, or why it stays. Removed only when no
/// staying container mounts it and it is anonymous, unlabelled, or left by a
/// Compose project that has no container any more.
pub(super) fn verdict(
    v: &DockerVolume,
    staying: &[&DockerContainer],
    apps: &InstalledImages,
    legacy_projects: &BTreeSet<String>,
) -> Option<KeepReason> {
    if staying.iter().any(|c| c.volumes.contains(&v.name)) {
        return Some(KeepReason::InUse);
    }
    if is_legacy_volume(v, legacy_projects) {
        return Some(KeepReason::Legacy);
    }
    match v.project() {
        Some(p) if apps.owns_project(p) => Some(KeepReason::InstalledApp),
        Some(p) if staying.iter().any(|c| c.project() == Some(p)) => Some(KeepReason::ProjectActive),
        Some(_) => None,
        None if v.labels.is_empty() || v.is_anonymous() => None,
        None => Some(KeepReason::UnknownOwner),
    }
}

pub(super) fn item(v: &DockerVolume) -> CleanupItem {
    CleanupItem {
        kind: ItemKind::Volume,
        id: v.name.clone(),
        name: v.name.clone(),
        size: v.size.unwrap_or(0),
    }
}
