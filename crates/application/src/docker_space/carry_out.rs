//! Carries a plan out, item by item, logging what goes.

use lar_domain::DomainError;
use lar_domain::docker_space::{
    CleanupItem, CleanupPlan, CleanupReport, DockerInventory, DockerSpace, FailedItem, ItemKind,
};

/// Removes the plan's items in order. A refused item is reported and the
/// rest go on; nothing is retried with force.
pub(super) async fn carry_out(
    space: &dyn DockerSpace,
    inventory: &DockerInventory,
    plan: CleanupPlan,
) -> CleanupReport {
    let mut report = CleanupReport::default();
    for item in plan.remove {
        match remove(space, inventory, &item).await {
            Ok(freed) => {
                tracing::info!(kind = ?item.kind, name = %item.name, bytes = freed, "docker cleanup removed");
                report.freed += freed;
                report.removed.push(CleanupItem { size: freed, ..item });
            }
            Err(e) => {
                tracing::warn!(kind = ?item.kind, name = %item.name, error = %e, "docker cleanup skipped");
                report.failed.push(FailedItem {
                    item,
                    reason: e.to_string(),
                });
            }
        }
    }
    tracing::info!(
        removed = report.removed.len(),
        failed = report.failed.len(),
        freed_bytes = report.freed,
        "docker cleanup done"
    );
    report
}

/// Removes one item; answers the bytes it freed.
async fn remove(
    space: &dyn DockerSpace,
    inventory: &DockerInventory,
    item: &CleanupItem,
) -> Result<u64, DomainError> {
    match item.kind {
        ItemKind::Container => space.remove_container(&item.id).await?,
        ItemKind::Image => {
            let image = inventory
                .images
                .iter()
                .find(|i| i.id == item.id)
                .ok_or_else(|| DomainError::NotFound(format!("image {}", item.name)))?;
            space.remove_image(image).await?;
        }
        ItemKind::Volume => space.remove_volume(&item.id).await?,
        ItemKind::BuildCache => return space.prune_build_cache().await,
    }
    Ok(item.size)
}
