use std::sync::Arc;

use lar_domain::DomainError;
use lar_domain::apps::{Job, JobId, JobLogLine};

use super::JobBoard;

/// Use case: a job with every log line it kept, while the board keeps the job.
#[derive(Clone, Debug)]
pub struct GetJobLog {
    board: Arc<JobBoard>,
}

impl GetJobLog {
    pub fn new(board: Arc<JobBoard>) -> Self {
        Self { board }
    }

    /// `NotFound` for a job this server run never had, or one pruned since.
    pub fn execute(&self, id: JobId) -> Result<(Job, Vec<JobLogLine>), DomainError> {
        self.board
            .log_since(id, 0)
            .ok_or_else(|| DomainError::NotFound(format!("job {id}")))
    }
}

#[cfg(test)]
mod tests {
    use lar_domain::apps::{AppId, JobKind};

    use super::super::fakes::{board, label};
    use super::*;

    #[test]
    fn known_jobs_only() {
        let board = board();
        let job = board
            .start(&AppId::parse("a").unwrap(), JobKind::Install, label("a"))
            .unwrap();
        let get = GetJobLog::new(board.clone());
        let (found, lines) = get.execute(job.id()).unwrap();
        assert_eq!((found.id, lines.len()), (job.id(), 1));
        assert!(matches!(get.execute(JobId(77)), Err(DomainError::NotFound(_))));
    }
}
