use lar_domain::apps::{Task, TaskRunner};

/// Runs background tasks on the Tokio runtime. They stop when the server shuts down.
#[derive(Debug, Clone, Copy, Default)]
pub struct TokioTaskRunner;

impl TaskRunner for TokioTaskRunner {
    fn spawn(&self, task: Task) {
        tokio::spawn(task);
    }
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]

    use super::*;

    #[tokio::test]
    async fn runs_the_task() {
        let (tx, rx) = tokio::sync::oneshot::channel();
        TokioTaskRunner.spawn(Box::pin(async move {
            tx.send(7).unwrap();
        }));
        assert_eq!(rx.await.unwrap(), 7);
    }
}
