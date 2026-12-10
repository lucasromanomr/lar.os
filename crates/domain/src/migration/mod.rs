//! Moving from another home server into Lar: what the old system holds and
//! what happens to each piece of it.

mod migration_source;
mod plan;
mod snapshot;

pub use migration_source::MigrationSource;
pub use plan::{Action, ItemKind, MigrationPlan, Note, PlanItem, Target};
pub use snapshot::{
    FeatureKind, Leftover, LeftoverKind, Snapshot, SourceAccount, SourceApp, SourceFeature, SourceKind,
    SourceLink, SourceMount, SourceShare,
};
