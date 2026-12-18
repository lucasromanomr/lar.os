use lar_domain::DomainError;
use lar_domain::backups::{BackupRepo, PlanId, Snapshot, SnapshotId, Subject, restore_folder_name};
use lar_domain::files::RelativePath;
use time::OffsetDateTime;

use super::activity::failure_code;
use super::copy_items::{start_again, stop_if_running};
use super::deps::repo_of;
use super::{Activity, BackupDeps, RestoreState, RestoreStatus};

/// The folder of Files restored snapshots go under.
const RESTORED: &str = "Restored";

/// Where a snapshot goes back to.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RestoreTarget {
    /// An app's snapshot, back in place; the current data is kept aside.
    App,
    /// Any snapshot, into a new folder under `Restored/`.
    Folder,
}

/// Use case: restore a snapshot. Checks run first; the restore itself goes on
/// in the background and its outcome shows in the overview.
#[derive(Debug, Clone)]
pub struct RestoreSnapshot {
    deps: BackupDeps,
}

impl RestoreSnapshot {
    pub fn new(deps: BackupDeps) -> Self {
        Self { deps }
    }

    pub async fn execute(
        &self,
        plan: PlanId,
        snapshot: SnapshotId,
        to: RestoreTarget,
    ) -> Result<RestoreStatus, DomainError> {
        let plan = self.deps.plan(plan).await?;
        self.start(repo_of(&plan), Some(plan.id), snapshot, Some(to))
            .await
    }

    /// Restores from an existing repository without a plan. Settings are only staged for offline recovery.
    pub async fn recover(
        &self,
        repo: BackupRepo,
        snapshot: SnapshotId,
    ) -> Result<RestoreStatus, DomainError> {
        self.start(repo, None, snapshot, None).await
    }

    async fn start(
        &self,
        repo: BackupRepo,
        plan: Option<PlanId>,
        snapshot: SnapshotId,
        to: Option<RestoreTarget>,
    ) -> Result<RestoreStatus, DomainError> {
        let busy = Activity::claim(&self.deps.activity)?;
        let found = self
            .deps
            .engine
            .snapshots(&repo)
            .await?
            .into_iter()
            .find(|s| s.id == snapshot || s.id.as_str().starts_with(snapshot.as_str()))
            .ok_or_else(|| DomainError::NotFound(format!("snapshot {snapshot}")))?;
        let job = match (to, &found.subject) {
            (None, Subject::System) => Job::Settings,
            (Some(RestoreTarget::App), _) => Job::App(self.app_paths(&found).await?),
            _ => Job::Folder(folder_for(&found)?),
        };
        let status = RestoreStatus {
            plan,
            snapshot: found.id.clone(),
            subject: found.subject.clone(),
            folder: match &job {
                Job::Folder(folder) => Some(folder.to_string()),
                Job::App(_) | Job::Settings => None,
            },
            settings_file: None,
            started_at: self.deps.clock.now(),
            state: RestoreState::Running,
        };
        self.deps.activity.set_restore(status.clone());
        let deps = self.deps.clone();
        self.deps.tasks.spawn(Box::pin(async move {
            let _busy = busy;
            let (state, settings_file) = match run(&deps, &repo, &found, job).await {
                Ok(settings_file) => (RestoreState::Done, settings_file),
                Err(e) => {
                    tracing::warn!(error = %e, snapshot = %found.id, "backup: restore failed");
                    (
                        RestoreState::Failed {
                            code: failure_code(&e),
                        },
                        None,
                    )
                }
            };
            deps.activity.end_restore(state, settings_file);
        }));
        Ok(status)
    }

    /// The paths an app snapshot may write back, after checking the app is here.
    async fn app_paths(&self, snapshot: &Snapshot) -> Result<Vec<std::path::PathBuf>, DomainError> {
        if matches!(snapshot.subject, Subject::AppUpdate(_)) {
            return Err(DomainError::conflict(
                "app_protection_separate",
                "recover this point through the app or restore a separate copy",
            ));
        }
        let (Subject::App(id) | Subject::AppSettings(id)) = &snapshot.subject else {
            return Err(DomainError::invalid(
                "backup_restore_not_app",
                "only an app's copy goes back in place",
            ));
        };
        if self.deps.apps.get(id).await?.is_none() {
            return Err(
                DomainError::conflict("backup_app_not_installed", format!("{id} is not installed"))
                    .with("app", id),
            );
        }
        let paths = self.deps.sources.restore_targets(snapshot).await?;
        if paths.is_empty() {
            return Err(DomainError::conflict(
                "backup_nothing_to_restore",
                "the copy holds none of the app's current folders",
            ));
        }
        Ok(paths)
    }
}

enum Job {
    Folder(RelativePath),
    App(Vec<std::path::PathBuf>),
    Settings,
}

fn folder_for(snapshot: &Snapshot) -> Result<RelativePath, DomainError> {
    RelativePath::parse(&format!("{RESTORED}/{}", restore_folder_name(snapshot)))
}

async fn run(
    deps: &BackupDeps,
    repo: &BackupRepo,
    snapshot: &Snapshot,
    job: Job,
) -> Result<Option<String>, DomainError> {
    match job {
        Job::Folder(folder) => deps
            .engine
            .restore_to(repo, &snapshot.id, &folder)
            .await
            .map(|()| None),
        Job::Settings => deps
            .engine
            .prepare_settings_recovery(repo, snapshot)
            .await
            .map(|path| Some(path.to_string_lossy().into_owned())),
        Job::App(paths) => {
            let (Subject::App(id) | Subject::AppSettings(id)) = &snapshot.subject else {
                return Ok(None);
            };
            let stopped = stop_if_running(deps, id).await?;
            let stamp = stamp(deps.clock.now());
            let restored = async {
                if deps.sources.restore_targets(snapshot).await? != paths {
                    return Err(DomainError::conflict(
                        "backup_storage_changed",
                        "the destination changed",
                    ));
                }
                deps.engine
                    .restore_in_place(repo, &snapshot.id, &paths, &stamp)
                    .await
            }
            .await;
            if let Some(id) = stopped {
                start_again(deps, &id).await;
            }
            restored.map(|()| None)
        }
    }
}

/// `20261211T042000Z`: the suffix of the folders kept aside.
fn stamp(now: std::time::SystemTime) -> String {
    let t = OffsetDateTime::from(now);
    format!(
        "{:04}{:02}{:02}T{:02}{:02}{:02}Z",
        t.year(),
        u8::from(t.month()),
        t.day(),
        t.hour(),
        t.minute(),
        t.second()
    )
}
