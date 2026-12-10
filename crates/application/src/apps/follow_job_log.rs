//! Following one job's log live: the lines it has, then new ones until it ends.

use std::collections::VecDeque;
use std::sync::Arc;

use futures_util::StreamExt;
use futures_util::stream;
use lar_domain::DomainError;
use lar_domain::apps::{EventStream, Job, JobId, JobLogEvent, JobLogLine};

use super::JobBoard;

/// Use case: a job's log lines, the kept ones first, then live; the stream ends
/// when the job does. Lines a slow reader missed on the feed are read back
/// from the board, so none is skipped while the board still keeps it.
#[derive(Clone, Debug)]
pub struct FollowJobLog {
    board: Arc<JobBoard>,
}

/// Where a reader is.
struct Reader {
    board: Arc<JobBoard>,
    id: JobId,
    feed: EventStream<JobLogEvent>,
    pending: VecDeque<JobLogLine>,
    last: u64,
    ended: bool,
}

impl FollowJobLog {
    pub fn new(board: Arc<JobBoard>) -> Self {
        Self { board }
    }

    /// `NotFound` for an unknown job. Dropping the stream stops following.
    pub fn execute(&self, id: JobId) -> Result<EventStream<JobLogLine>, DomainError> {
        // Listen before reading what is kept, so no line falls between the two.
        let feed = self.board.watch_logs();
        let (job, lines) = self
            .board
            .log_since(id, 0)
            .ok_or_else(|| DomainError::NotFound(format!("job {id}")))?;
        let reader = Reader {
            board: self.board.clone(),
            id,
            feed,
            pending: lines.into(),
            last: 0,
            ended: job.phase.is_final(),
        };
        Ok(EventStream::new(stream::unfold(reader, next_line)))
    }

    /// The job as it is now, for the closing event; `None` once pruned.
    pub fn job(&self, id: JobId) -> Option<Job> {
        self.board.get(id)
    }
}

async fn next_line(mut r: Reader) -> Option<(JobLogLine, Reader)> {
    loop {
        if let Some(line) = r.pending.pop_front() {
            if line.seq > r.last {
                r.last = line.seq;
                return Some((line, r));
            }
            continue;
        }
        if r.ended {
            return None;
        }
        match r.feed.next().await {
            None => return None,
            Some(JobLogEvent::Line { job, line }) if job == r.id => {
                if line.seq == r.last + 1 {
                    r.pending.push_back(line);
                } else if line.seq > r.last {
                    r.catch_up();
                }
            }
            Some(JobLogEvent::Ended { job }) if job == r.id => {
                r.catch_up();
                r.ended = true;
            }
            Some(_) => {}
        }
    }
}

impl Reader {
    /// Reads every line after the last one sent from the board; a job the
    /// board dropped meanwhile ends the stream.
    fn catch_up(&mut self) {
        match self.board.log_since(self.id, self.last) {
            Some((_, lines)) => self.pending.extend(lines),
            None => self.ended = true,
        }
    }
}

#[cfg(test)]
mod tests {
    use lar_domain::apps::{AppId, JobKind, JobLogLevel};

    use super::super::fakes::{board, label};
    use super::*;

    #[tokio::test]
    async fn replays_then_follows_until_the_job_ends() {
        let board = board();
        let job = board
            .start(&AppId::parse("a").unwrap(), JobKind::Install, label("a"))
            .unwrap();
        job.log(JobLogLevel::Info, "kept");
        let follow = FollowJobLog::new(board.clone());
        let stream = follow.execute(job.id()).unwrap();
        let id = job.id();
        let writer = tokio::spawn(async move {
            for n in 0..3 {
                job.log(JobLogLevel::Info, &format!("live {n}"));
                tokio::task::yield_now().await;
            }
            job.finish(Ok(()));
        });
        let texts: Vec<_> = stream.map(|l| l.text).collect().await;
        writer.await.unwrap();
        assert_eq!(
            texts,
            [
                "Install of A started",
                "kept",
                "live 0",
                "live 1",
                "live 2",
                "Done"
            ]
        );
        assert!(follow.job(id).unwrap().phase.is_final());
        assert!(matches!(follow.execute(JobId(9)), Err(DomainError::NotFound(_))));
    }

    #[tokio::test]
    async fn a_finished_job_replays_and_ends() {
        let board = board();
        let job = board
            .start(&AppId::parse("a").unwrap(), JobKind::Remove, label("a"))
            .unwrap();
        let id = job.id();
        job.finish(Ok(()));
        let lines: Vec<_> = FollowJobLog::new(board).execute(id).unwrap().collect().await;
        assert_eq!(lines.len(), 2);
    }
}
