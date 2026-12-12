//! Move one running app's managed data to a verified local disk.

use std::sync::Arc;

use lar_domain::DomainError;
use lar_domain::apps::{AppId, ComposeFile, ContainerAction, JobKind, JobPhase};

use super::{AppsRuntime, JobHandle, JobTicket};
use crate::backups::Activity;

#[derive(Clone, Debug)]
pub struct MoveAppData {
    rt: AppsRuntime,
    activity: Arc<Activity>,
}

impl MoveAppData {
    pub fn new(rt: AppsRuntime, activity: Arc<Activity>) -> Self {
        Self { rt, activity }
    }

    /// The active folder relative to Files, if it has moved.
    pub async fn location(&self, id: &AppId) -> Result<Option<String>, DomainError> {
        super::require(self.rt.repo.as_ref(), id).await?;
        self.rt
            .files
            .active_data(id)
            .await?
            .map(|p| {
                p.strip_prefix(self.rt.defaults.files_root.trim_end_matches('/'))
                    .and_then(|s| s.strip_prefix('/'))
                    .map(str::to_owned)
                    .ok_or(DomainError::Forbidden)
            })
            .transpose()
    }

    pub async fn execute(&self, id: &AppId, uuid: String) -> Result<JobTicket, DomainError> {
        if uuid.is_empty() || uuid.len() > 64 || !uuid.bytes().all(|c| c.is_ascii_hexdigit() || c == b'-') {
            return Err(DomainError::invalid(
                "app_disk_missing",
                "invalid filesystem UUID",
            ));
        }
        let app = super::require(self.rt.repo.as_ref(), id).await?;
        let label = self.rt.label_of(&app).await?;
        let guard = Activity::claim(&self.activity)?;
        let job = self.rt.board.start(id, JobKind::Reconfigure, label)?;
        let ticket = JobTicket {
            job_id: job.id(),
            app_id: id.clone(),
        };
        self.rt.run(job, move |rt, job| async move {
            let _guard = guard;
            relocate(&rt, &job, &uuid).await
        });
        Ok(ticket)
    }
}

async fn relocate(rt: &AppsRuntime, job: &JobHandle, uuid: &str) -> Result<(), DomainError> {
    let id = job.app();
    let project = id.project();
    let old = rt
        .files
        .read_compose(id)
        .await?
        .ok_or_else(|| DomainError::NotFound("app compose".into()))?;
    // Require the original file too: later settings changes must start with logical paths.
    let base = rt.files.read_base(id).await?.ok_or_else(|| {
        DomainError::conflict("app_data_unsupported", "the app has no saved base compose file")
    })?;
    let base = ComposeFile::parse(&base)?;
    let settings = rt.settings.get(id).await?;
    let source = rt.files.data_dir(id);
    ComposeFile::parse(&old)?.relocate_data(&source, &source)?;
    let mut running = false;
    for container in rt.engine.list_containers().await? {
        if container.project.as_deref() != Some(project.as_str()) {
            continue;
        }
        running = container.state.is_running();
        if !running {
            break;
        }
    }
    if !running {
        return Err(DomainError::conflict(
            "app_move_needs_running",
            "start the app first",
        ));
    }
    job.phase(JobPhase::Queued, "Checking disk and available space");
    rt.files.check_data_move(id, uuid).await?;

    let mut switched = false;
    let result = async {
        job.phase(JobPhase::Queued, "Stopping containers before the copy");
        rt.engine.control(&project, ContainerAction::Stop).await?;
        job.phase(JobPhase::Queued, "Copying and verifying the managed data");
        rt.files.move_data(id, uuid).await?;
        switched = true;
        rt.launch(job, &base, &settings).await
    }
    .await;
    if let Err(error) = result {
        job.phase(JobPhase::RollingBack, "Restoring the original data location");
        let restored = async {
            if switched {
                rt.files.restore_location(id).await?;
            }
            let path = rt.files.write_compose(id, &old).await?;
            rt.compose.up(&project, &path, &|_| {}).await
        }
        .await;
        if let Err(e) = restored {
            tracing::warn!(app = %id, error = %e, "could not restart after a failed data move");
            return Err(DomainError::conflict(
                "app_move_recovery_failed",
                "could not restart the original project",
            ));
        }
        return Err(error);
    }
    Ok(())
}

#[cfg(test)]
#[path = "move_app_data_tests.rs"]
mod tests;
