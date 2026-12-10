//! The overview: what each category holds and what a cleanup could free.

use super::{CleanupPlan, ContainerRun, DockerInventory, ItemKind};

/// One category of the overview.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct CategoryUsage {
    pub count: u64,
    pub size: u64,
    /// Not used now: images no container runs, stopped containers, volumes
    /// no container mounts, cache records no build uses.
    pub unused_count: u64,
    pub unused_size: u64,
    /// What the cleanup rules would remove of it.
    pub reclaimable_count: u64,
    pub reclaimable: u64,
}

/// Docker's disk use by category.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct SpaceUsage {
    pub images: CategoryUsage,
    pub containers: CategoryUsage,
    pub volumes: CategoryUsage,
    pub build_cache: CategoryUsage,
}

impl SpaceUsage {
    /// Measures `inventory`; `plan` is a plan of every category over it.
    pub fn measure(inventory: &DockerInventory, plan: &CleanupPlan) -> Self {
        let inv = inventory;
        let used_images = |id: &str| inv.containers.iter().any(|c| c.image_id == id);
        let mounted = |name: &String| inv.containers.iter().any(|c| c.volumes.contains(name));
        // Shared layers are counted once, through the image that shares the most.
        let shared = inv.images.iter().filter_map(|i| i.shared_size).max().unwrap_or(0);
        let unused_images: Vec<_> = inv.images.iter().filter(|i| !used_images(&i.id)).collect();
        let stopped: Vec<_> = inv
            .containers
            .iter()
            .filter(|c| c.run == ContainerRun::Stopped)
            .collect();
        let unmounted: Vec<_> = inv.volumes.iter().filter(|v| !mounted(&v.name)).collect();
        let cache = inv.build_cache;
        Self {
            images: CategoryUsage {
                count: count(inv.images.len()),
                size: inv.images.iter().map(|i| i.unique_size()).sum::<u64>() + shared,
                unused_count: count(unused_images.len()),
                unused_size: unused_images.iter().map(|i| i.unique_size()).sum(),
                ..reclaim(plan, ItemKind::Image)
            },
            containers: CategoryUsage {
                count: count(inv.containers.len()),
                size: inv.containers.iter().map(|c| c.size).sum(),
                unused_count: count(stopped.len()),
                unused_size: stopped.iter().map(|c| c.size).sum(),
                ..reclaim(plan, ItemKind::Container)
            },
            volumes: CategoryUsage {
                count: count(inv.volumes.len()),
                size: inv.volumes.iter().filter_map(|v| v.size).sum(),
                unused_count: count(unmounted.len()),
                unused_size: unmounted.iter().filter_map(|v| v.size).sum(),
                ..reclaim(plan, ItemKind::Volume)
            },
            build_cache: CategoryUsage {
                count: cache.count,
                size: cache.size,
                unused_count: 0,
                unused_size: cache.reclaimable,
                ..reclaim(plan, ItemKind::BuildCache)
            },
        }
    }

    /// Bytes a cleanup of every category would free.
    pub fn reclaimable(&self) -> u64 {
        [self.images, self.containers, self.volumes, self.build_cache]
            .iter()
            .map(|c| c.reclaimable)
            .sum()
    }
}

fn count(n: usize) -> u64 {
    u64::try_from(n).unwrap_or(u64::MAX)
}

fn reclaim(plan: &CleanupPlan, kind: ItemKind) -> CategoryUsage {
    let items: Vec<_> = plan.removing(kind).collect();
    CategoryUsage {
        reclaimable_count: count(items.len()),
        reclaimable: items.iter().map(|i| i.size).sum(),
        ..CategoryUsage::default()
    }
}
