use lar_domain::DomainError;
use lar_domain::imports::{ImportJobId, ImportQueue};
use tokio::sync::mpsc;

/// Jobs waiting for the worker, in a bounded channel: a full queue refuses new
/// jobs instead of growing without limit.
#[derive(Debug, Clone)]
pub struct ChannelImportQueue {
    tx: mpsc::Sender<ImportJobId>,
}

impl ChannelImportQueue {
    /// The queue and the receiving end for the single worker.
    pub fn new(capacity: usize) -> (Self, mpsc::Receiver<ImportJobId>) {
        let (tx, rx) = mpsc::channel(capacity);
        (Self { tx }, rx)
    }
}

impl ImportQueue for ChannelImportQueue {
    fn enqueue(&self, id: ImportJobId) -> Result<(), DomainError> {
        self.tx.try_send(id).map_err(|e| match e {
            mpsc::error::TrySendError::Full(_) => {
                DomainError::Conflict("too many imports are waiting".into())
            }
            mpsc::error::TrySendError::Closed(_) => DomainError::Unavailable("the import worker"),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn bounded_and_ordered() {
        let (queue, mut rx) = ChannelImportQueue::new(2);
        queue.enqueue(1).unwrap();
        queue.enqueue(2).unwrap();
        assert!(matches!(queue.enqueue(3), Err(DomainError::Conflict(_))));
        assert_eq!(rx.recv().await, Some(1));
        assert_eq!(rx.recv().await, Some(2));
        drop(rx);
        assert!(matches!(queue.enqueue(4), Err(DomainError::Unavailable(_))));
    }
}
