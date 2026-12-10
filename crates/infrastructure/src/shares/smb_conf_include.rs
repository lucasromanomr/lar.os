//! Adds LarOS's `include =` line to Samba's own `smb.conf`, the only change
//! LarOS makes to that file. The text change is the domain's
//! [`with_include`]; this module does the careful file work around it:
//!
//! 1. Read `smb.conf` (a symlink is followed, so the real file is changed).
//! 2. Write the new text to a sibling temporary file with the same mode and owner.
//! 3. Have `testparm` check that file; a refusal stops here.
//! 4. Back up the old file as `smb.conf.lar-backup-<UTC time>` (the newest
//!    [`KEEP_BACKUPS`] are kept).
//! 5. `rename` the temporary file over `smb.conf`, so Samba reads the old or
//!    the new file, never half of one.
//!
//! Any failure before step 5 leaves `smb.conf` as it was.

use std::io;
use std::os::unix::fs::MetadataExt;
use std::path::{Path, PathBuf};
use std::time::Duration;

use lar_domain::DomainError;
use lar_domain::shares::{IncludeChange, with_include};
use tokio::io::AsyncWriteExt;

use super::command::run_at;
use super::samba_conf_file::reason;

/// How long `testparm` may take on the whole `smb.conf`.
const TESTPARM_LIMIT: Duration = Duration::from_secs(20);
/// Backups of `smb.conf` kept next to it.
pub(super) const KEEP_BACKUPS: usize = 3;

/// Adds `include = <include>` to the `[global]` section of `main`, checked
/// with the `testparm` program first. See the module header for the steps.
pub(super) async fn add_include(
    main: &Path,
    include: &str,
    testparm: &Path,
) -> Result<IncludeChange, DomainError> {
    let real = tokio::fs::canonicalize(main)
        .await
        .map_err(|e| read_error(main, e))?;
    let text = tokio::fs::read_to_string(&real)
        .await
        .map_err(|e| read_error(main, e))?;
    let Some(new) = with_include(&text, include) else {
        return Ok(IncludeChange::AlreadyPresent);
    };
    let staged = sibling(&real, &format!("lar-new-{}", std::process::id()), true);
    let outcome = replace(&real, &staged, &text, &new, testparm).await;
    if outcome.is_err() {
        let _ = tokio::fs::remove_file(&staged).await;
    }
    outcome.map(|()| IncludeChange::Added)
}

async fn replace(
    real: &Path,
    staged: &Path,
    old: &str,
    new: &str,
    testparm: &Path,
) -> Result<(), DomainError> {
    write_like(real, staged, new).await.map_err(write_error)?;
    check(staged, testparm).await?;
    // Someone may have edited smb.conf while testparm ran: never overwrite that.
    let now = tokio::fs::read_to_string(real)
        .await
        .map_err(|e| read_error(real, e))?;
    if now != old {
        return Err(DomainError::Conflict(
            "smb.conf changed while LarOS was adding its include line; try again".into(),
        ));
    }
    backup(real).await.map_err(write_error)?;
    tokio::fs::rename(staged, real).await.map_err(write_error)?;
    if let Some(dir) = real.parent()
        && let Ok(dir) = tokio::fs::File::open(dir).await
    {
        // The rename itself survives a power cut only once the folder is synced.
        let _ = dir.sync_all().await;
    }
    Ok(())
}

/// Writes `text` to `target` with the mode and owner of `like`, synced to disk.
async fn write_like(like: &Path, target: &Path, text: &str) -> io::Result<()> {
    let meta = tokio::fs::metadata(like).await?;
    let mut file = tokio::fs::File::create(target).await?;
    file.write_all(text.as_bytes()).await?;
    file.set_permissions(meta.permissions()).await?;
    let owned = target.to_path_buf();
    let (uid, gid) = (meta.uid(), meta.gid());
    tokio::task::spawn_blocking(move || std::os::unix::fs::chown(owned, Some(uid), Some(gid)))
        .await
        .map_err(io::Error::other)??;
    file.sync_all().await
}

/// `testparm` must accept the whole new configuration (includes too).
async fn check(staged: &Path, testparm: &Path) -> Result<(), DomainError> {
    let finished = run_at(
        "testparm",
        testparm,
        ["-s".as_ref(), "--suppress-prompt".as_ref(), staged.as_os_str()],
        None,
        TESTPARM_LIMIT,
    )
    .await?;
    if !finished.success() {
        return Err(DomainError::Invalid(format!(
            "Samba refused smb.conf with LarOS's include line: {}",
            reason(&finished.stderr)
        )));
    }
    Ok(())
}

/// Copies `real` to a dated backup next to it and drops the oldest backups.
async fn backup(real: &Path) -> io::Result<()> {
    let now = time::OffsetDateTime::now_utc();
    let stamp = format!(
        "{:04}{:02}{:02}T{:02}{:02}{:02}Z",
        now.year(),
        u8::from(now.month()),
        now.day(),
        now.hour(),
        now.minute(),
        now.second()
    );
    tokio::fs::copy(real, sibling(real, &format!("lar-backup-{stamp}"), false)).await?;
    prune_backups(real).await
}

/// Keeps the newest [`KEEP_BACKUPS`] backups; their names sort by time.
async fn prune_backups(real: &Path) -> io::Result<()> {
    let Some(dir) = real.parent() else { return Ok(()) };
    let prefix = format!("{}.lar-backup-", file_name(real));
    let mut backups = Vec::new();
    let mut entries = tokio::fs::read_dir(dir).await?;
    while let Some(entry) = entries.next_entry().await? {
        if entry.file_name().to_str().is_some_and(|n| n.starts_with(&prefix)) {
            backups.push(entry.path());
        }
    }
    backups.sort();
    let extra = backups.len().saturating_sub(KEEP_BACKUPS);
    for old in &backups[..extra] {
        tokio::fs::remove_file(old).await?;
    }
    Ok(())
}

/// `smb.conf.<suffix>` next to `real`; hidden (`.smb.conf.<suffix>`) for temporaries.
fn sibling(real: &Path, suffix: &str, hidden: bool) -> PathBuf {
    let dot = if hidden { "." } else { "" };
    real.with_file_name(format!("{dot}{}.{suffix}", file_name(real)))
}

fn file_name(path: &Path) -> String {
    path.file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_default()
}

fn read_error(main: &Path, e: io::Error) -> DomainError {
    if e.kind() == io::ErrorKind::NotFound {
        return DomainError::NotFound(main.display().to_string());
    }
    DomainError::Read {
        what: "smb.conf",
        reason: e.to_string(),
    }
}

fn write_error(e: io::Error) -> DomainError {
    DomainError::external("smb.conf", e)
}

#[cfg(test)]
#[path = "smb_conf_include_tests.rs"]
mod tests;
