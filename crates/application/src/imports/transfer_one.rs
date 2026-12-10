//! One copy operation: settle the target name against what is already on
//! disk (skipping true duplicates), then transfer with progress snapshots.

use std::sync::atomic::{AtomicU64, Ordering};

use lar_domain::DomainError;
use lar_domain::files::{FileName, RelativePath};
use lar_domain::imports::{CancelSignal, CopyOp, ImportJob, Transfer, numbered};

use super::ImportDeps;

/// Bytes between two progress snapshots while a file is copied.
const SNAPSHOT_EVERY: u64 = 4 * 1024 * 1024;
/// Highest `name (n)` tried before giving up on a file.
const MAX_NUMBER: u32 = 1000;

/// What happened to one file.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Outcome {
    /// Copied (or moved); carries the bytes written.
    Copied(u64),
    /// The destination already holds the same content.
    Duplicate,
    Cancelled,
}

/// Brings in `op` for `job`, publishing a snapshot every few MiB.
pub(super) async fn transfer_one(
    deps: &ImportDeps,
    job: &ImportJob,
    op: &CopyOp,
    cancel: &CancelSignal,
) -> Result<Outcome, DomainError> {
    let Some(target) = free_target(deps, job.request.skip_duplicates, op).await? else {
        return Ok(Outcome::Duplicate);
    };
    let written = AtomicU64::new(0);
    let progress = |n: u64| {
        let before = written.fetch_add(n, Ordering::Relaxed);
        if (before + n) / SNAPSHOT_EVERY != before / SNAPSHOT_EVERY {
            let mut snapshot = job.clone();
            snapshot.progress.bytes_done += before + n;
            deps.hub.publish(&snapshot);
        }
    };
    let op = CopyOp { target, ..op.clone() };
    match deps
        .files
        .transfer(&op, job.request.mode, cancel, &progress)
        .await?
    {
        Transfer::Done => Ok(Outcome::Copied(written.load(Ordering::Relaxed))),
        Transfer::Cancelled => Ok(Outcome::Cancelled),
    }
}

/// The planned target, or `name (n)` when it is taken by other content;
/// `None` when a taken name already holds this very file (with `skip_duplicates`).
async fn free_target(
    deps: &ImportDeps,
    skip_duplicates: bool,
    op: &CopyOp,
) -> Result<Option<RelativePath>, DomainError> {
    let dir = op.target.parent().unwrap_or_default();
    let name = op.target.name().unwrap_or_default();
    for n in 1..=MAX_NUMBER {
        let candidate = dir.child(&FileName::parse(&numbered(name, n))?);
        match deps.files.size_of(&candidate).await? {
            None => return Ok(Some(candidate)),
            Some(size) if skip_duplicates && size == op.size => {
                if deps.files.same_content(&op.source, &candidate).await? {
                    return Ok(None);
                }
            }
            Some(_) => {}
        }
    }
    Err(DomainError::Conflict(format!(
        "too many files named like {}",
        op.target
    )))
}
