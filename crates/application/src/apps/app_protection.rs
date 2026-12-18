//! Per-app policy and review of the precise sources used by the backup engine.

use std::sync::Arc;

use lar_domain::DomainError;
use lar_domain::apps::{AppId, UpdatePoint, UpdatePointStore, UpdateProtection, protects_app};
use lar_domain::backups::{BackupPlan, PlanId, SourcePaths, Subject};

use super::{AppsRuntime, JobHandle, UpdateApp};
use crate::backups::{BackupDeps, BusyGuard};

mod capture;
mod recover;
mod resume;
#[cfg(test)]
mod tests;

/// Wired after both the application and backup ports exist.
#[derive(Clone)]
pub struct AppProtection {
    deps: BackupDeps,
    points: Arc<dyn UpdatePointStore>,
}

/// Administrative view. No credentials or Compose content.
pub struct ProtectionView {
    pub policy: UpdateProtection,
    pub plans: Vec<(PlanId, String)>,
    pub coverage: SourcePaths,
    pub points: Vec<UpdatePoint>,
    /// Only the newest point may qualify. The job checks again before writing.
    pub can_restore_latest: bool,
}

impl std::fmt::Debug for AppProtection {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("AppProtection").finish_non_exhaustive()
    }
}

impl std::fmt::Debug for ProtectionView {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("ProtectionView")
            .field("policy", &self.policy)
            .field("can_restore_latest", &self.can_restore_latest)
            .finish_non_exhaustive()
    }
}

impl AppProtection {
    /// Reuse the same repository, lock and sources as scheduled backups.
    pub fn new(deps: BackupDeps, points: Arc<dyn UpdatePointStore>) -> Self {
        Self { deps, points }
    }

    async fn plan(&self, app: &AppId, plan: PlanId) -> Result<BackupPlan, DomainError> {
        self.deps
            .plans
            .get(plan)
            .await?
            .filter(|p| protects_app(p, app))
            .ok_or_else(missing_plan)
    }
}

fn missing_plan() -> DomainError {
    DomainError::conflict(
        "app_protection_plan",
        "choose a backup plan covering this app's data",
    )
}

fn unavailable() -> DomainError {
    DomainError::conflict(
        "app_protection_unavailable",
        "a complete app recovery point could not be verified",
    )
}

fn separate_only() -> DomainError {
    DomainError::conflict(
        "app_protection_separate",
        "in-place recovery is unavailable for this point",
    )
}

impl AppsRuntime {
    fn protection_service(&self) -> Result<&AppProtection, DomainError> {
        self.protection.get().ok_or_else(unavailable)
    }

    /// The app board is held from this read until the end of the image change.
    pub(super) async fn protection_plan(&self, id: &AppId) -> Result<Option<PlanId>, DomainError> {
        let Some(service) = self.protection.get() else {
            return Ok(None);
        };
        match service.points.policy(id).await? {
            UpdateProtection::Off => Ok(None),
            UpdateProtection::Missing => Err(missing_plan()),
            UpdateProtection::Required(plan) => Ok(Some(plan)),
        }
    }

    /// Keep scheduled backups out of a protected upgrade until it commits or rolls back.
    pub(super) async fn protect(
        &self,
        job: &JobHandle,
        plan: Option<PlanId>,
    ) -> Result<Option<BusyGuard>, DomainError> {
        let Some(plan) = plan else { return Ok(None) };
        let service = self.protection_service()?;
        let guard = service.deps.reserve()?;
        let plan = service.plan(job.app(), plan).await?;
        service.capture(self, job, &plan).await.map_err(|err| {
            tracing::warn!(error = %err, "pre-update recovery point failed");
            // Keep the fixed check label. Do not expose raw process output to a job.
            match &err {
                DomainError::Rule {
                    code: "app_protection_unavailable",
                    ..
                } => err,
                DomainError::Rule { code, .. } => unavailable().with("check", code),
                DomainError::External { what, .. }
                | DomainError::Read { what, .. }
                | DomainError::Unavailable(what) => unavailable().with("check", what),
                _ => unavailable().with("check", "capture"),
            }
        })?;
        Ok(Some(guard))
    }
}

impl UpdateApp {
    /// The managed sources, exclusions and compatible plans for an installed app.
    pub async fn protection(&self, id: &AppId) -> Result<ProtectionView, DomainError> {
        super::require(self.rt.repo.as_ref(), id).await?;
        let service = self.rt.protection_service()?;
        let policy = service.points.policy(id).await?;
        let plans = service
            .deps
            .plans
            .list()
            .await?
            .into_iter()
            .filter(|p| protects_app(p, id))
            .map(|p| (p.id, p.settings.name))
            .collect();
        // A disconnected Docker daemon must not hide the existing points. A
        // separate folder recovery only needs the original repository.
        let coverage = service
            .deps
            .sources
            .paths(&Subject::App(id.clone()))
            .await
            .unwrap_or_default();
        let points = service.points.recent(id).await?;
        let can_restore_latest = match points.first() {
            Some(point) => service.prepare(&self.rt, id, point, &coverage).await.is_ok(),
            None => false,
        };
        Ok(ProtectionView {
            policy,
            plans,
            coverage,
            points,
            can_restore_latest,
        })
    }

    /// Saving the choice is independent of any pending image tag draft.
    pub async fn configure_protection(&self, id: &AppId, plan: Option<PlanId>) -> Result<(), DomainError> {
        let _app = self.rt.board.reserve(id)?;
        super::require(self.rt.repo.as_ref(), id).await?;
        let service = self.rt.protection_service()?;
        let _busy = service.deps.reserve()?;
        if let Some(plan) = plan {
            service.plan(id, plan).await?;
            if !service.deps.engine.available().await {
                return Err(DomainError::Unavailable("restic"));
            }
        }
        service.points.configure(id, plan).await
    }
}
