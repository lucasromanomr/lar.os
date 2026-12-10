use std::time::SystemTime;

use super::ImportRequest;

/// Database id of an import job.
pub type ImportJobId = i64;

/// Error messages kept per job; later ones are counted, not stored.
pub const MAX_ERRORS: usize = 50;

/// Where a job is in its life.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum JobStatus {
    Queued,
    Running,
    /// Finished; some files may have failed (see the errors).
    Done,
    /// Stopped before the end: nothing could be listed, or the server restarted.
    Failed,
    Cancelled,
}

impl JobStatus {
    /// Done, failed or cancelled: the job will not change any more.
    pub fn is_finished(self) -> bool {
        matches!(self, Self::Done | Self::Failed | Self::Cancelled)
    }

    /// The name stored in the database and sent to clients.
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Queued => "queued",
            Self::Running => "running",
            Self::Done => "done",
            Self::Failed => "failed",
            Self::Cancelled => "cancelled",
        }
    }

    /// The inverse of [`Self::as_str`].
    pub fn parse(s: &str) -> Option<Self> {
        [
            Self::Queued,
            Self::Running,
            Self::Done,
            Self::Failed,
            Self::Cancelled,
        ]
        .into_iter()
        .find(|status| status.as_str() == s)
    }
}

/// How far a job got.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ImportProgress {
    pub files_total: u64,
    /// Copied or moved.
    pub files_done: u64,
    /// Skipped as duplicates.
    pub files_skipped: u64,
    pub files_failed: u64,
    pub bytes_total: u64,
    /// Bytes copied plus bytes of skipped files, so it reaches `bytes_total`.
    pub bytes_done: u64,
    /// Source path of the file being copied now.
    pub current: Option<String>,
    /// The first [`MAX_ERRORS`] problems, `path: reason`.
    pub errors: Vec<String>,
}

impl ImportProgress {
    /// Records a failed file; the message is kept while there is room.
    pub fn fail(&mut self, message: String) {
        self.files_failed += 1;
        if self.errors.len() < MAX_ERRORS {
            self.errors.push(message);
        }
    }
}

/// One import, queued, running or finished.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ImportJob {
    pub id: ImportJobId,
    pub request: ImportRequest,
    pub status: JobStatus,
    pub progress: ImportProgress,
    pub created_at: SystemTime,
    pub started_at: Option<SystemTime>,
    pub finished_at: Option<SystemTime>,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn statuses_round_trip() {
        for s in [
            JobStatus::Queued,
            JobStatus::Running,
            JobStatus::Done,
            JobStatus::Failed,
            JobStatus::Cancelled,
        ] {
            assert_eq!(JobStatus::parse(s.as_str()), Some(s));
        }
        assert_eq!(JobStatus::parse("paused"), None);
        assert!(!JobStatus::Running.is_finished() && JobStatus::Cancelled.is_finished());
    }

    #[test]
    fn errors_are_capped_but_counted() {
        let mut p = ImportProgress::default();
        for i in 0..MAX_ERRORS + 5 {
            p.fail(format!("e{i}"));
        }
        assert_eq!(p.errors.len(), MAX_ERRORS);
        assert_eq!(p.files_failed, (MAX_ERRORS + 5) as u64);
    }
}
