//! Bounded restic metadata and binary streams. Untrusted names never become
//! filesystem paths on this machine or argument values in Docker.

use std::process::Stdio;

use lar_domain::backups::{MemosCopy, TrialFailure};
use serde_json::Value;
use tokio::io::{AsyncRead, AsyncReadExt, AsyncWrite, AsyncWriteExt};
use tokio::process::Command;

use super::Restic;
use TrialFailure::{Capacity, Data};

const MAX_BYTES: u64 = 64 * 1024 * 1024;
const MAX_LISTING: u64 = 256 * 1024;
const DB: &str = "of=/var/opt/memos/memos_prod.db";
const WAL: &str = "of=/var/opt/memos/memos_prod.db-wal";

pub(super) struct File {
    path: String,
    size: u64,
    pub(super) target: &'static str,
}

fn source(restic: &Restic<'_>) -> Command {
    let mut command = Command::new(restic.program);
    command
        .env_clear()
        .env(
            "PATH",
            "/usr/local/sbin:/usr/local/bin:/usr/sbin:/usr/bin:/sbin:/bin",
        )
        .env("RESTIC_REPOSITORY", &restic.repo)
        .env("RESTIC_PASSWORD", restic.password)
        .args(["--no-cache", "--no-lock"])
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .kill_on_drop(true);
    command
}

/// Read file sizes before extracting anything. Request only the expected nodes.
pub(super) async fn list(restic: &Restic<'_>, copy: &MemosCopy<'_>) -> Result<Vec<File>, TrialFailure> {
    let db = copy.database();
    let mut child = source(restic)
        .args([
            "ls",
            "--json",
            copy.snapshot().as_str(),
            &db,
            &format!("{db}-wal"),
            &format!("{db}-journal"),
        ])
        .spawn()
        .map_err(|_| Data)?;
    let mut listing = String::new();
    let mut output = child.stdout.take().ok_or(Data)?.take(MAX_LISTING + 1);
    let bytes = output.read_to_string(&mut listing).await.map_err(|_| Data)?;
    if bytes as u64 > MAX_LISTING {
        return Err(Capacity);
    }
    if !child.wait().await.is_ok_and(|s| s.success()) {
        return Err(Data);
    }
    parse(&listing, &db)
}

fn parse(listing: &str, db: &str) -> Result<Vec<File>, TrialFailure> {
    let mut files: Vec<File> = Vec::new();
    let mut left = MAX_BYTES;
    let wal = format!("{db}-wal");
    for line in listing.lines() {
        let row: Value = serde_json::from_str(line).map_err(|_| Data)?;
        // The first line holds the snapshot itself, which has no node path.
        if row.get("paths").is_some() && row.get("path").is_none() {
            continue;
        }
        let path = row["path"].as_str().ok_or(Data)?;
        let size = row["size"].as_u64().unwrap_or_default();
        if row["type"] != "file" {
            return Err(Data);
        }
        let target = if path == db && size >= 512 {
            DB
        } else if path == wal && size >= 32 {
            WAL
        } else if size == 0 && (path == wal || path == format!("{db}-journal")) {
            continue;
        } else {
            // A non-empty rollback journal needs a different recovery path.
            return Err(Data);
        };
        if files.iter().any(|file| file.target == target) {
            return Err(Data);
        }
        left = left.checked_sub(size).ok_or(Capacity)?;
        files.push(File {
            path: path.to_owned(),
            size,
            target,
        });
    }
    if !files.iter().any(|file| file.target == DB) {
        return Err(Data);
    }
    Ok(files)
}

/// Stream the selected file through pipes only. Do not let restic diagnostics,
/// passwords or the contents of the restored database reach logs.
pub(super) async fn dump(
    restic: &Restic<'_>,
    copy: &MemosCopy<'_>,
    file: &File,
    target: &mut (impl AsyncWrite + Unpin),
) -> Result<(), TrialFailure> {
    let mut child = source(restic)
        .args(["dump", copy.snapshot().as_str(), &file.path])
        .spawn()
        .map_err(|_| Data)?;
    let mut output = child.stdout.take().ok_or(Data)?;
    transfer(&mut output, target, file).await?;
    if !child.wait().await.is_ok_and(|s| s.success()) {
        return Err(Data);
    }
    Ok(())
}

async fn transfer(
    input: &mut (impl AsyncRead + Unpin),
    target: &mut (impl AsyncWrite + Unpin),
    file: &File,
) -> Result<(), TrialFailure> {
    let mut header = [0; 16];
    input.read_exact(&mut header).await.map_err(|_| Data)?;
    if file.target == DB && &header != b"SQLite format 3\0" {
        return Err(Data);
    }
    if file.target == WAL && !matches!(header[..4], [0x37, 0x7f, 0x06, 0x82 | 0x83]) {
        return Err(Data);
    }
    target.write_all(&header).await.map_err(|_| Data)?;
    let expected = file.size.checked_sub(header.len() as u64).ok_or(Data)?;
    let bytes = tokio::io::copy(&mut (&mut *input).take(expected), target)
        .await
        .map_err(|_| Data)?;
    if bytes != expected || input.read(&mut [0]).await.map_err(|_| Data)? != 0 {
        return Err(Data);
    }
    Ok(())
}

#[cfg(test)]
#[path = "archive_tests.rs"]
mod tests;
