use std::sync::Arc;

use lar_domain::apps::Job;

use super::job_board::JobBoard;

/// Use case: the jobs of this server run, newest first.
#[derive(Clone, Debug)]
pub struct ListJobs {
    board: Arc<JobBoard>,
}

impl ListJobs {
    pub fn new(board: Arc<JobBoard>) -> Self {
        Self { board }
    }

    pub fn execute(&self) -> Vec<Job> {
        self.board.list()
    }
}
