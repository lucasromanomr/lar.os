//! The monthly restore test (plan D6): proof that a plan's copies can really
//! be brought back, not only that runs end without errors.

use std::time::{Duration, SystemTime};

use super::{BackupPlan, Snapshot, Subject};

/// How often a plan with the test turned on is tested by itself.
pub const TEST_EVERY: Duration = Duration::from_secs(30 * 24 * 60 * 60);

/// Largest copy a test restores in full; bigger ones are only read back in
/// part by the repository check, so a test never fills the disk.
pub const MAX_TEST_RESTORE_BYTES: u64 = 1 << 30;

/// How a test ended.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TestOutcome {
    Passed,
    /// `code` names the first problem found (`errors.<code>` in the UI).
    Failed {
        code: String,
    },
}

/// One restore test of a plan.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RestoreTest {
    pub at: SystemTime,
    pub outcome: TestOutcome,
    /// The item whose newest copy was restored and verified; `None` when no
    /// copy was small enough or the test stopped before.
    pub restored: Option<Subject>,
    /// Items whose newest copy is missing or older than the schedule allows.
    pub stale: Vec<Subject>,
}

impl RestoreTest {
    pub fn passed(&self) -> bool {
        self.outcome == TestOutcome::Passed
    }
}

/// Whether the monthly test is owed: turned on, and a month has passed since
/// the last test (or since the plan was made).
pub fn test_due(plan: &BackupPlan, now: SystemTime) -> bool {
    if !plan.settings.restore_test {
        return false;
    }
    let since = plan.last_test.as_ref().map_or(plan.created_at, |t| t.at);
    now.duration_since(since).is_ok_and(|age| age >= TEST_EVERY)
}

/// The copy a test restores: the newest settings copy (always small), or else
/// the smallest newest copy of an item known to be at most
/// [`MAX_TEST_RESTORE_BYTES`]. Older restic versions report no sizes, so
/// only the settings copy qualifies there.
pub fn pick_test_snapshot(snapshots: &[Snapshot]) -> Option<&Snapshot> {
    let newest = |subject: &Subject| {
        snapshots
            .iter()
            .filter(|s| &s.subject == subject)
            .max_by_key(|s| s.time)
    };
    if let Some(system) = newest(&Subject::System) {
        return Some(system);
    }
    snapshots
        .iter()
        .filter(|s| newest(&s.subject).is_some_and(|n| n.id == s.id))
        .filter_map(|s| {
            s.size_bytes
                .filter(|b| *b <= MAX_TEST_RESTORE_BYTES)
                .map(|b| (b, s))
        })
        .min_by_key(|(bytes, _)| *bytes)
        .map(|(_, s)| s)
}

#[cfg(test)]
#[path = "restore_test_tests.rs"]
mod tests;
