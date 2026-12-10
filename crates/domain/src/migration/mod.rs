//! Moving from another home server into LarOS: what the old system holds and
//! what happens to each piece of it.

mod app_installer;
mod image_pin;
mod legacy_stacks;
mod migration_source;
mod plan;
mod snapshot;

pub use app_installer::AppInstaller;
pub use image_pin::{RunningImage, pin_running_images};
pub use legacy_stacks::{LegacyStacks, PARKED_MARKER, is_parked};
pub use migration_source::MigrationSource;
pub use plan::{Action, ItemKind, MigrationPlan, Note, PlanItem, Target};
pub use snapshot::{
    FeatureKind, Leftover, LeftoverKind, Snapshot, SourceAccount, SourceApp, SourceFeature, SourceKind,
    SourceLink, SourceMount, SourceShare,
};
