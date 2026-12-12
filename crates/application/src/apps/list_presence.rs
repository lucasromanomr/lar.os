//! What every app icon on the desktop shows: installed apps with their
//! presence, and apps still being installed as "ghost" icons.

use std::sync::Arc;

use lar_domain::DomainError;
use lar_domain::apps::{AppEvent, AppId, AppLabel, AppPresence, Job, JobKind};

use super::{AppView, JobBoard, ListApps};

/// Docker actions that change what an app's icon shows.
const STATE_ACTIONS: [&str; 9] = [
    "start", "stop", "die", "kill", "restart", "pause", "unpause", "destroy", "oom",
];

/// One icon: an installed app, or one an install job is bringing.
#[derive(Debug, Clone, PartialEq)]
pub struct PresenceEntry {
    pub app_id: AppId,
    /// The name and icon to draw (the user's own when set).
    pub label: AppLabel,
    pub presence: AppPresence,
    /// The job working on the app now, for its progress.
    pub job: Option<Job>,
    /// Not installed yet: an install job runs for it.
    pub ghost: bool,
}

/// Every icon, with whether Docker answered.
#[derive(Debug, Clone, PartialEq)]
pub struct PresenceOverview {
    pub docker_available: bool,
    pub apps: Vec<PresenceEntry>,
}

/// A change to one icon: its new entry, or `None` when it should go (a failed
/// install, a finished removal).
#[derive(Debug, Clone, PartialEq)]
pub struct PresenceChange {
    pub app_id: AppId,
    pub entry: Option<PresenceEntry>,
}

/// Use case: app presences for the desktop, in full or as events change them.
#[derive(Clone, Debug)]
pub struct ListPresence {
    list: ListApps,
    board: Arc<JobBoard>,
}

impl ListPresence {
    pub fn new(list: ListApps, board: Arc<JobBoard>) -> Self {
        Self { list, board }
    }

    /// Installed apps, then ghosts for apps being installed, oldest job first.
    pub async fn execute(&self) -> Result<PresenceOverview, DomainError> {
        let overview = self.list.execute().await?;
        let mut apps: Vec<PresenceEntry> = overview.apps.into_iter().map(installed).collect();
        let mut installs: Vec<Job> = self
            .board
            .list()
            .into_iter()
            .filter(|j| j.kind == JobKind::Install && !j.phase.is_final())
            .collect();
        installs.reverse();
        for job in installs {
            if !apps.iter().any(|a| a.app_id == job.app_id) {
                apps.push(ghost(job));
            }
        }
        Ok(PresenceOverview {
            docker_available: overview.docker_available,
            apps,
        })
    }

    /// The icon `event` changes, if any. A running job answers from the job
    /// alone; a finished job or a container change asks Docker again.
    pub async fn for_event(&self, event: &AppEvent) -> Result<Option<PresenceChange>, DomainError> {
        let app_id = match event {
            AppEvent::Job(job) if !job.phase.is_final() => {
                return Ok(Some(PresenceChange {
                    app_id: job.app_id.clone(),
                    entry: Some(running(job)),
                }));
            }
            AppEvent::Job(job) => &job.app_id,
            AppEvent::Container { app_id, action } if is_state_change(action) => app_id,
            AppEvent::Container { .. } => return Ok(None),
        };
        let entry = self
            .execute()
            .await?
            .apps
            .into_iter()
            .find(|a| &a.app_id == app_id);
        Ok(Some(PresenceChange {
            app_id: app_id.clone(),
            entry,
        }))
    }
}

/// The entry of an app while `job` runs on it. Only an install makes a
/// ghost; other jobs run on installed apps, whose label the job carries.
fn running(job: &Job) -> PresenceEntry {
    if job.kind == JobKind::Install {
        return ghost(job.clone());
    }
    PresenceEntry {
        app_id: job.app_id.clone(),
        label: job.label.clone(),
        presence: AppPresence::of_job(job.kind),
        job: Some(job.clone()),
        ghost: false,
    }
}

fn installed(view: AppView) -> PresenceEntry {
    PresenceEntry {
        label: AppLabel {
            name: view.app.name,
            icon: view.app.icon,
        },
        app_id: view.app.id,
        presence: view.presence,
        job: view.job,
        ghost: false,
    }
}

fn ghost(job: Job) -> PresenceEntry {
    PresenceEntry {
        app_id: job.app_id.clone(),
        label: job.label.clone(),
        presence: AppPresence::active(&job),
        job: Some(job),
        ghost: true,
    }
}

fn is_state_change(action: &str) -> bool {
    STATE_ACTIONS.contains(&action)
}

#[cfg(test)]
#[path = "list_presence_tests.rs"]
mod tests;
