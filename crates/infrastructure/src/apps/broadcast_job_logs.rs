//! The live feed of job log lines over a Tokio broadcast channel.

use lar_domain::apps::{EventStream, JobLogEvent, JobLogFeed};
use tokio::sync::broadcast;

use super::broadcast_app_events::listen;

/// Lines kept for a slow listener before it starts skipping; a reader that
/// skips reads the missed lines back from the job board.
const CAPACITY: usize = 1024;

/// The job log feed over a Tokio broadcast channel.
#[derive(Debug, Clone)]
pub struct BroadcastJobLogs {
    tx: broadcast::Sender<JobLogEvent>,
}

impl Default for BroadcastJobLogs {
    fn default() -> Self {
        Self {
            tx: broadcast::channel(CAPACITY).0,
        }
    }
}

impl JobLogFeed for BroadcastJobLogs {
    fn publish(&self, event: JobLogEvent) {
        // No listener is not an error: nobody watches this log.
        let _ = self.tx.send(event);
    }

    fn subscribe(&self) -> EventStream<JobLogEvent> {
        listen(self.tx.subscribe())
    }
}

#[cfg(test)]
mod tests {
    use futures_util::StreamExt;
    use lar_domain::apps::JobId;

    use super::*;

    #[tokio::test]
    async fn listeners_get_events_from_now_on() {
        let feed = BroadcastJobLogs::default();
        feed.publish(JobLogEvent::Ended { job: JobId(1) });
        let mut events = feed.subscribe();
        feed.publish(JobLogEvent::Ended { job: JobId(2) });
        assert_eq!(events.next().await, Some(JobLogEvent::Ended { job: JobId(2) }));
    }
}
