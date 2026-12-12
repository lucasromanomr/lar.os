//! An optional requirement to capture managed data before changing an app image.

use std::collections::BTreeMap;
use std::time::SystemTime;

use async_trait::async_trait;

use super::{AppId, ComposeDigest, ImageRef, ImageTagOverride};
use crate::DomainError;
use crate::backups::{BackupPlan, BackupProfile, PlanId, SnapshotId};

/// A deleted plan leaves protection armed. Reusing its row id must not redirect copies.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum UpdateProtection {
    #[default]
    Off,
    Required(PlanId),
    Missing,
}

/// Only plans that actually include the app's data are eligible.
pub fn protects_app(plan: &BackupPlan, id: &AppId) -> bool {
    match plan.settings.profile {
        BackupProfile::Full => true,
        BackupProfile::Custom | BackupProfile::Legacy => plan.settings.apps.includes(id),
        BackupProfile::System | BackupProfile::AppSettings => false,
    }
}

/// The snapshot holds the Compose text. Keep only fingerprints and version metadata here.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct UpdatePoint {
    pub plan: PlanId,
    pub snapshot: SnapshotId,
    pub created_at: SystemTime,
    pub version: Option<String>,
    pub base: ComposeDigest,
    pub rendered: ComposeDigest,
    pub images: BTreeMap<String, ImageRef>,
    pub tags: Vec<ImageTagOverride>,
    pub skipped: Vec<String>,
}

/// Policy and recent recovery points for one installation.
#[async_trait]
pub trait UpdatePointStore: Send + Sync {
    /// Persist the exact set of originally running containers before a copy.
    /// An empty slice clears the marker as soon as the app has restarted.
    async fn remember_running(&self, app: &AppId, containers: &[String]) -> Result<(), DomainError>;
    /// Copies interrupted before the original app had resumed.
    async fn stopped_for_copy(&self) -> Result<BTreeMap<AppId, Vec<String>>, DomainError>;
    /// The policy, including an unavailable destination.
    async fn policy(&self, app: &AppId) -> Result<UpdateProtection, DomainError>;
    /// A missing plan here means the administrator explicitly disabled the policy.
    async fn configure(&self, app: &AppId, plan: Option<PlanId>) -> Result<(), DomainError>;
    /// Newest points first. Retention may already have removed a snapshot.
    async fn recent(&self, app: &AppId) -> Result<Vec<UpdatePoint>, DomainError>;
    /// Commit only after the repository reports the snapshot.
    async fn record(&self, app: &AppId, point: &UpdatePoint) -> Result<(), DomainError>;
}
