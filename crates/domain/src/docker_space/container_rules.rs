//! Which stopped containers a cleanup may remove.

use std::collections::BTreeSet;

use super::legacy::is_legacy_container;
use super::{CleanupItem, ContainerRun, DockerContainer, InstalledImages, ItemKind, KeepReason};

/// Labels LarOS puts on the containers it runs itself (`lar.component`).
const LAR_LABEL_PREFIX: &str = "lar.";

/// `None` for a container that is not a candidate at all (it runs);
/// `Some(None)` to remove it; `Some(Some(reason))` to keep it.
pub(super) fn verdict(
    c: &DockerContainer,
    apps: &InstalledImages,
    legacy_projects: &BTreeSet<String>,
) -> Option<Option<KeepReason>> {
    if c.run == ContainerRun::Active {
        return None;
    }
    if c.labels.keys().any(|k| k.starts_with(LAR_LABEL_PREFIX)) {
        return Some(Some(KeepReason::System));
    }
    let project = c.project();
    if project.is_some_and(|p| apps.owns_project(p)) {
        return Some(Some(KeepReason::InstalledApp));
    }
    if is_legacy_container(c) || project.is_some_and(|p| legacy_projects.contains(p)) {
        return Some(Some(KeepReason::Legacy));
    }
    Some(None)
}

pub(super) fn item(c: &DockerContainer) -> CleanupItem {
    CleanupItem {
        kind: ItemKind::Container,
        id: c.id.clone(),
        name: c.name.clone(),
        size: c.size,
    }
}
