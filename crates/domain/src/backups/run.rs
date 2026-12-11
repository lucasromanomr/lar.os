use std::time::SystemTime;

use super::{PlanId, SnapshotId, Subject};

/// Row id of a run.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct RunId(pub i64);

/// Where a run stands.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RunState {
    Running,
    /// Every item was copied.
    Done,
    /// At least one item failed.
    Failed,
    /// LarOS stopped before the run ended.
    Interrupted,
}

/// How one item of a run ended.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ItemOutcome {
    Done {
        snapshot: SnapshotId,
        added_bytes: u64,
    },
    /// `code` is a stable error code for the UI (`internal` when unknown).
    Failed {
        code: String,
    },
}

/// One item of a run.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ItemResult {
    pub subject: Subject,
    pub outcome: ItemOutcome,
    /// Paths the item uses that the backup left out.
    pub skipped: Vec<String>,
}

/// One run of a plan, saved as it goes so its progress can be shown.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BackupRun {
    pub id: RunId,
    pub plan: PlanId,
    pub started_at: SystemTime,
    pub finished_at: Option<SystemTime>,
    pub state: RunState,
    pub items: Vec<ItemResult>,
}

impl BackupRun {
    /// New data stored by all copies of the run.
    pub fn added_bytes(&self) -> u64 {
        self.items
            .iter()
            .map(|i| match i.outcome {
                ItemOutcome::Done { added_bytes, .. } => added_bytes,
                ItemOutcome::Failed { .. } => 0,
            })
            .sum()
    }

    /// Ends the run: `Failed` when any item failed.
    pub fn finish(&mut self, at: SystemTime) {
        let failed = self
            .items
            .iter()
            .any(|i| matches!(i.outcome, ItemOutcome::Failed { .. }));
        self.state = if failed { RunState::Failed } else { RunState::Done };
        self.finished_at = Some(at);
    }
}
