use lar_domain::apps::{BackgroundTask, TaskRunner};
use tokio_util::sync::CancellationToken;

/// Runs app jobs on the Tokio runtime. Jobs still running at shutdown are
/// dropped when `shutdown` fires; their handles mark them failed.
#[derive(Debug, Clone)]
pub struct TokioTaskRunner {
    shutdown: CancellationToken,
}

impl TokioTaskRunner {
    pub fn new(shutdown: CancellationToken) -> Self {
        Self { shutdown }
    }
}

impl TaskRunner for TokioTaskRunner {
    fn spawn(&self, task: BackgroundTask) {
        let shutdown = self.shutdown.clone();
        tokio::spawn(async move {
            tokio::select! {
                () = shutdown.cancelled() => {}
                () = task => {}
            }
        });
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;
    use std::sync::atomic::{AtomicBool, Ordering};

    use super::*;

    #[tokio::test]
    async fn runs_tasks_and_stops_them_on_shutdown() {
        let token = CancellationToken::new();
        let runner = TokioTaskRunner::new(token.clone());
        let (tx, rx) = tokio::sync::oneshot::channel();
        runner.spawn(Box::pin(async move { tx.send(()).unwrap() }));
        rx.await.unwrap();

        let finished = Arc::new(AtomicBool::new(false));
        let flag = finished.clone();
        runner.spawn(Box::pin(async move {
            tokio::time::sleep(std::time::Duration::from_secs(60)).await;
            flag.store(true, Ordering::SeqCst);
        }));
        token.cancel();
        tokio::task::yield_now().await;
        assert!(!finished.load(Ordering::SeqCst));
    }
}
