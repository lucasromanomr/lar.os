//! Durable progress files shared with deploy/install.sh.

use std::io::{Error, ErrorKind, SeekFrom};
use std::path::PathBuf;
use std::time::SystemTime;

use async_trait::async_trait;
use lar_domain::DomainError;
use lar_domain::updates::{
    InstallJournal, InstallLogLine, InstallOutcome, InstallProgress, InstallStep, Version,
};
use serde::{Deserialize, Serialize};
use time::{OffsetDateTime, format_description::well_known::Rfc3339};
use tokio::fs::{self, File, OpenOptions};
use tokio::io::{AsyncReadExt, AsyncSeekExt, AsyncWriteExt};

const TAIL_BYTES: u64 = 128 * 1024;
const TAIL_LINES: usize = 200;

const STATE: &str = "progress.json";
const LOG: &str = "progress.log";

/// Reads and writes the update journal outside the swappable installation.
#[derive(Debug)]
pub struct FileInstallJournal(PathBuf);

impl FileInstallJournal {
    /// Uses the same updates directory as the downloaded packages.
    pub fn new(dir: PathBuf) -> Self {
        Self(dir)
    }
}

fn journal_error(error: impl std::fmt::Display) -> DomainError {
    DomainError::external("update progress", error)
}

pub(super) fn stamp(at: SystemTime) -> Result<String, DomainError> {
    OffsetDateTime::from(at).format(&Rfc3339).map_err(journal_error)
}

fn parse_time(at: &str) -> Result<SystemTime, DomainError> {
    OffsetDateTime::parse(at, &Rfc3339)
        .map(Into::into)
        .map_err(journal_error)
}

#[derive(Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct DiskProgress {
    started_at: String,
    updated_at: String,
    from: Option<String>,
    to: Option<String>,
    step: String,
    download_percent: u8,
    rollback_from: Option<String>,
    outcome: String,
    finished_at: Option<String>,
}

fn parse_step(raw: &str) -> Result<InstallStep, DomainError> {
    InstallStep::ALL
        .into_iter()
        .find(|s| s.as_str() == raw)
        .ok_or_else(|| journal_error("unknown installer step"))
}

impl TryFrom<DiskProgress> for InstallProgress {
    type Error = DomainError;

    fn try_from(disk: DiskProgress) -> Result<Self, Self::Error> {
        let outcome = InstallOutcome::ALL
            .into_iter()
            .find(|o| o.as_str() == disk.outcome)
            .ok_or_else(|| journal_error("unknown installer outcome"))?;
        Ok(Self {
            started_at: parse_time(&disk.started_at)?,
            updated_at: parse_time(&disk.updated_at)?,
            from: disk.from.as_deref().map(Version::parse).transpose()?,
            to: disk.to.as_deref().map(Version::parse).transpose()?,
            step: parse_step(&disk.step)?,
            download_percent: disk.download_percent.min(100),
            rollback_from: disk.rollback_from.as_deref().map(parse_step).transpose()?,
            outcome,
            finished_at: disk.finished_at.as_deref().map(parse_time).transpose()?,
        })
    }
}

impl TryFrom<&InstallProgress> for DiskProgress {
    type Error = DomainError;

    fn try_from(state: &InstallProgress) -> Result<Self, Self::Error> {
        Ok(Self {
            started_at: stamp(state.started_at)?,
            updated_at: stamp(state.updated_at)?,
            from: state.from.as_ref().map(ToString::to_string),
            to: state.to.as_ref().map(ToString::to_string),
            step: state.step.as_str().to_owned(),
            download_percent: state.download_percent,
            rollback_from: state.rollback_from.map(|step| step.as_str().to_owned()),
            outcome: state.outcome.as_str().to_owned(),
            finished_at: state.finished_at.map(stamp).transpose()?,
        })
    }
}

fn optional<T>(result: Result<T, Error>) -> Result<Option<T>, DomainError> {
    match result {
        Ok(value) => Ok(Some(value)),
        Err(e) if e.kind() == ErrorKind::NotFound => Ok(None),
        Err(e) => Err(journal_error(e)),
    }
}

#[async_trait]
impl InstallJournal for FileInstallJournal {
    async fn read(&self) -> Result<Option<InstallProgress>, DomainError> {
        let Some(bytes) = optional(fs::read(self.0.join(STATE)).await)? else {
            return Ok(None);
        };
        let disk: DiskProgress = serde_json::from_slice(&bytes).map_err(journal_error)?;
        Ok(Some(disk.try_into()?))
    }

    async fn record(&self, state: &InstallProgress, message: &str) -> Result<(), DomainError> {
        let disk = DiskProgress::try_from(state)?;
        let json = serde_json::to_vec(&disk).map_err(journal_error)?;
        fs::create_dir_all(&self.0).await.map_err(journal_error)?;
        let mut log = OpenOptions::new()
            .create(true)
            .append(true)
            .open(self.0.join(LOG))
            .await
            .map_err(journal_error)?;
        let level = if state.outcome == InstallOutcome::Failed {
            "error"
        } else {
            "info"
        };
        let line = format!("{}\t{}\t{}\t{message}\n", disk.started_at, disk.updated_at, level);
        log.write_all(line.as_bytes()).await.map_err(journal_error)?;
        log.flush().await.map_err(journal_error)?;

        let temp = self.0.join("progress.json.rust.tmp");
        fs::write(&temp, json).await.map_err(journal_error)?;
        fs::rename(temp, self.0.join(STATE)).await.map_err(journal_error)
    }

    async fn lines(&self, started_at: SystemTime) -> Result<Vec<InstallLogLine>, DomainError> {
        let Some(mut log) = optional(File::open(self.0.join(LOG)).await)? else {
            return Ok(Vec::new());
        };
        let length = log.metadata().await.map_err(journal_error)?.len();
        let start = length.saturating_sub(TAIL_BYTES);
        log.seek(SeekFrom::Start(start)).await.map_err(journal_error)?;
        let mut bytes = Vec::new();
        log.take(length - start)
            .read_to_end(&mut bytes)
            .await
            .map_err(journal_error)?;
        Ok(tail(&bytes, start, &stamp(started_at)?))
    }
}

fn tail(bytes: &[u8], mut offset: u64, attempt: &str) -> Vec<InstallLogLine> {
    let mut lines = bytes.split_inclusive(|&b| b == b'\n');
    if offset > 0 {
        offset += lines.next().map_or(0, |line| line.len() as u64);
    }
    let mut recent = std::collections::VecDeque::with_capacity(TAIL_LINES);
    for raw in lines {
        offset += raw.len() as u64;
        let Some(line) = raw.strip_suffix(b"\n").and_then(|s| std::str::from_utf8(s).ok()) else {
            continue;
        };
        let mut fields = line.splitn(4, '\t');
        if let (Some(id), Some(at), Some(level), Some(text)) =
            (fields.next(), fields.next(), fields.next(), fields.next())
            && id == attempt
            && let Ok(at) = parse_time(at)
        {
            if recent.len() == TAIL_LINES {
                recent.pop_front();
            }
            recent.push_back(InstallLogLine {
                seq: offset,
                at,
                error: level == "error",
                text: text.into(),
            });
        }
    }
    recent.into()
}

#[cfg(test)]
mod tests;
