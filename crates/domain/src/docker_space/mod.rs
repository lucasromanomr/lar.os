//! Docker space: how much disk Docker holds, and the rules that decide what a
//! cleanup may remove without touching LarOS apps, rollbacks or the old
//! system's stacks (`docs/features/docker-space.md`).

mod auto_clean;
mod container_rules;
mod image_rules;
mod installed;
mod inventory;
mod legacy;
mod plan;
mod report;
mod scope;
mod space_port;
mod usage;
mod volume_rules;

#[cfg(test)]
mod plan_tests;

pub use auto_clean::{AUTO_CLEAN_EVERY, AutoClean, AutoCleanStore};
pub use installed::InstalledImages;
pub use inventory::{BuildCache, ContainerRun, DockerContainer, DockerImage, DockerInventory, DockerVolume};
pub use legacy::mentions_legacy;
pub use plan::{CleanupItem, CleanupPlan, ItemKind, KeepReason, KeptItem, plan_cleanup};
pub use report::{CleanupReport, FailedItem};
pub use scope::CleanupScope;
pub use space_port::DockerSpace;
pub use usage::{CategoryUsage, SpaceUsage};
