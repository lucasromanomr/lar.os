//! The cleanup plan: what goes, what stays and why. The preview shows it, the
//! cleanup carries it out, and both build it with [`plan_cleanup`].

use std::collections::BTreeSet;

use super::legacy::legacy_projects;
use super::{CleanupScope, DockerContainer, DockerInventory, InstalledImages};
use super::{container_rules, image_rules, volume_rules};

/// The category an item belongs to, in the order a cleanup removes them:
/// containers first, so the images and volumes they held become free.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum ItemKind {
    Container,
    Image,
    Volume,
    BuildCache,
}

/// Something a cleanup can remove.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CleanupItem {
    pub kind: ItemKind,
    /// Docker's id (a volume's name; `build-cache` for the build cache).
    pub id: String,
    /// What people know it by: a container's name, an image's tag, a volume's name.
    pub name: String,
    /// Bytes removing it frees, as far as Docker can tell.
    pub size: u64,
}

/// Why a rule kept an item.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum KeepReason {
    /// A container that stays uses it.
    InUse,
    /// An installed app's Compose file or pin names this image.
    AppImage,
    /// A `lar-rollback/…` image, kept for rolling an update back.
    Rollback,
    /// It belongs to the old system (Home io, CasaOS…), parked or not.
    Legacy,
    /// It belongs to an installed app's Compose project.
    InstalledApp,
    /// A part of LarOS itself (a `lar.*` label, like the Cloudflare connector).
    System,
    /// Its Compose project still has containers.
    ProjectActive,
    /// Labels from some other tool: whoever made it may still need it.
    UnknownOwner,
}

/// An item a rule kept, with the reason.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct KeptItem {
    pub item: CleanupItem,
    pub reason: KeepReason,
}

/// The whole plan, in removal order.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct CleanupPlan {
    pub remove: Vec<CleanupItem>,
    pub kept: Vec<KeptItem>,
}

impl CleanupPlan {
    /// Bytes the whole plan frees.
    pub fn reclaimable(&self) -> u64 {
        self.remove.iter().map(|i| i.size).sum()
    }

    /// Items of one category to remove.
    pub fn removing(&self, kind: ItemKind) -> impl Iterator<Item = &CleanupItem> {
        self.remove.iter().filter(move |i| i.kind == kind)
    }

    /// Adds `item` to the removals when `kept` is `None`, else to the kept list.
    pub(super) fn judge(&mut self, item: CleanupItem, kept: Option<KeepReason>) {
        match kept {
            None => self.remove.push(item),
            Some(reason) => self.kept.push(KeptItem { item, reason }),
        }
    }
}

/// Plans a cleanup of `scope` over `inventory`, keeping what `apps` and the
/// old system need. Containers the plan removes no longer hold their image or
/// volumes, so a cleanup of several categories frees what they left behind.
pub fn plan_cleanup(inventory: &DockerInventory, scope: CleanupScope, apps: &InstalledImages) -> CleanupPlan {
    let mut plan = CleanupPlan::default();
    let legacy = legacy_projects(&inventory.containers);
    if scope.stopped_containers {
        for c in &inventory.containers {
            if let Some(kept) = container_rules::verdict(c, apps, &legacy) {
                plan.judge(container_rules::item(c), kept);
            }
        }
    }
    let gone: BTreeSet<&str> = plan
        .removing(ItemKind::Container)
        .map(|i| i.id.as_str())
        .collect();
    let staying: Vec<&DockerContainer> = inventory
        .containers
        .iter()
        .filter(|c| !gone.contains(c.id.as_str()))
        .collect();
    if scope.images {
        for image in &inventory.images {
            plan.judge(
                image_rules::item(image),
                image_rules::verdict(image, &staying, apps),
            );
        }
    }
    if scope.volumes {
        for volume in &inventory.volumes {
            let kept = volume_rules::verdict(volume, &staying, apps, &legacy);
            plan.judge(volume_rules::item(volume), kept);
        }
    }
    let cache = inventory.build_cache;
    if scope.build_cache && cache.reclaimable > 0 {
        plan.remove.push(CleanupItem {
            kind: ItemKind::BuildCache,
            id: "build-cache".into(),
            name: "build cache".into(),
            size: cache.reclaimable,
        });
    }
    plan
}
