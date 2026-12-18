//! What the backups feature is doing now: one run or restore at a time on the
//! whole server, and the last restore's outcome for the page to show.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::SystemTime;

use lar_domain::DomainError;
use lar_domain::backups::{PlanId, SnapshotId, Subject};

/// Where a restore stands.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RestoreState {
    Running,
    Done,
    Failed { code: String },
}

/// The last restore started since LarOS started.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RestoreStatus {
    /// The plan, when restoring through a saved plan.
    pub plan: Option<PlanId>,
    pub snapshot: SnapshotId,
    pub subject: Subject,
    /// The folder of Files it goes to, when restoring to Files.
    pub folder: Option<String>,
    /// The private file ready to apply offline, when recovering settings.
    pub settings_file: Option<String>,
    pub started_at: SystemTime,
    pub state: RestoreState,
}

/// Shared by every use case of the feature.
#[derive(Debug, Default)]
pub struct Activity {
    busy: AtomicBool,
    restore: Mutex<Option<RestoreStatus>>,
    testing: Mutex<Option<PlanId>>,
    sending: Mutex<Option<PlanId>>,
}

/// Holds the feature busy until dropped; owned, so a background task can keep it.
#[derive(Debug)]
pub struct BusyGuard(Arc<Activity>);

impl Drop for BusyGuard {
    fn drop(&mut self) {
        if let Ok(mut slot) = self.0.sending.lock() {
            *slot = None;
        }
        self.0.busy.store(false, Ordering::Release);
    }
}

impl Activity {
    /// Claims the feature, or `backup_already_running`.
    pub(crate) fn claim(this: &Arc<Self>) -> Result<BusyGuard, DomainError> {
        if this.busy.swap(true, Ordering::AcqRel) {
            return Err(DomainError::conflict(
                "backup_already_running",
                "a backup or restore is already running",
            ));
        }
        Ok(BusyGuard(this.clone()))
    }

    /// Whether a run or restore is going on.
    pub fn is_busy(&self) -> bool {
        self.busy.load(Ordering::Acquire)
    }

    pub fn restore(&self) -> Option<RestoreStatus> {
        self.restore.lock().map(|r| r.clone()).unwrap_or_default()
    }

    /// The plan whose restore test is running, if any.
    pub fn testing(&self) -> Option<PlanId> {
        self.testing.lock().map(|t| *t).unwrap_or_default()
    }

    pub(super) fn sending(&self, id: PlanId) -> bool {
        self.sending.lock().is_ok_and(|slot| *slot == Some(id))
    }

    pub(super) fn set_sending(&self, id: PlanId) {
        if let Ok(mut slot) = self.sending.lock() {
            *slot = Some(id);
        }
    }

    pub(super) fn set_testing(&self, plan: Option<PlanId>) {
        if let Ok(mut slot) = self.testing.lock() {
            *slot = plan;
        }
    }

    pub(super) fn set_restore(&self, status: RestoreStatus) {
        if let Ok(mut slot) = self.restore.lock() {
            *slot = Some(status);
        }
    }

    pub(super) fn end_restore(&self, state: RestoreState, settings_file: Option<String>) {
        if let Ok(mut slot) = self.restore.lock()
            && let Some(status) = slot.as_mut()
        {
            status.state = state;
            status.settings_file = settings_file;
        }
    }
}

/// The stable code a failure shows as in the UI.
pub(super) fn failure_code(err: &DomainError) -> String {
    match err {
        DomainError::Rule { code, .. } => (*code).to_owned(),
        DomainError::Unavailable("restic") => "backup_engine_missing".to_owned(),
        DomainError::NotFound(_) => "not_found".to_owned(),
        _ => "internal".to_owned(),
    }
}
