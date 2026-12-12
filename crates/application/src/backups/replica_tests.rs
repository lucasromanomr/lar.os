//! A connection failure between copies does not alter the completed local run.

use super::*;
use async_trait::async_trait;
use lar_domain::DomainError;
use std::sync::{Arc, Mutex};
use std::time::Duration;

struct Queue {
    pending: Mutex<Vec<SnapshotId>>,
    sent: Mutex<Vec<SnapshotId>>,
    retry: Mutex<Option<SystemTime>>,
    offline: Mutex<bool>,
}

#[async_trait]
impl ReplicaStore for Queue {
    async fn status(&self, _: PlanId) -> Result<Option<ReplicaStatus>, DomainError> {
        Ok(Some(ReplicaStatus {
            drive: 1,
            name: "Private".into(),
            folder: ReplicaFolder::from_key("0123456789abcdef0123456789abcdef")?,
            keep_last: 3,
            pending: self.pending.lock().unwrap().len().try_into().unwrap(),
            sent: self.sent.lock().unwrap().len().try_into().unwrap(),
            missed: 0,
            retry_at: *self.retry.lock().unwrap(),
            last_sent: None,
        }))
    }
    async fn enable(&self, _: PlanId, _: i64, _: u16) -> Result<(), DomainError> {
        Ok(())
    }
    async fn disable(&self, _: PlanId) -> Result<(), DomainError> {
        Ok(())
    }
    async fn due(&self, now: SystemTime) -> Result<Option<PlanId>, DomainError> {
        let ready = self.retry.lock().unwrap().is_some_and(|at| at <= now);
        Ok(ready.then_some(PlanId(1)))
    }
    async fn next(&self, _: PlanId) -> Result<Option<SnapshotId>, DomainError> {
        Ok(self.pending.lock().unwrap().first().cloned())
    }
    async fn complete(
        &self,
        _: PlanId,
        id: &SnapshotId,
        sent: Option<SystemTime>,
    ) -> Result<(), DomainError> {
        if sent.is_some() {
            self.sent.lock().unwrap().push(id.clone());
        }
        *self.retry.lock().unwrap() = None;
        self.pending.lock().unwrap().remove(0);
        Ok(())
    }
    async fn defer(&self, _: PlanId, retry: SystemTime) -> Result<(), DomainError> {
        *self.retry.lock().unwrap() = Some(retry);
        Ok(())
    }
}

#[async_trait]
impl ReplicaTarget for Queue {
    async fn writable(&self, _: i64) -> Result<(), DomainError> {
        Ok(())
    }
    async fn send(&self, _: &BackupRepo, id: &SnapshotId, _: &ReplicaStatus) -> Result<(), DomainError> {
        if self.sent.lock().unwrap().len() == 1 && *self.offline.lock().unwrap() {
            return Err(DomainError::Unavailable("Drive"));
        }
        assert!(!self.sent.lock().unwrap().contains(id));
        Ok(())
    }
}

async fn setup() -> (World, Arc<Queue>, PlanId) {
    let mut w = world(FakeEngine::default());
    let id = with_plan(&w).await.id;
    let ids = ["11111111", "22222222", "33333333"].map(|id| SnapshotId::parse(id).unwrap());
    let queue = Arc::new(Queue {
        pending: Mutex::new(ids.to_vec()),
        sent: Mutex::default(),
        retry: Mutex::default(),
        offline: Mutex::new(true),
    });
    w.deps.replica = Some(ReplicaPorts {
        store: queue.clone(),
        target: queue.clone(),
    });
    *w.engine.snapshots.lock().unwrap() = ids
        .into_iter()
        .map(|id| Snapshot {
            id,
            subject: Subject::System,
            time: SystemTime::UNIX_EPOCH + NOW,
            paths: vec![],
            size_bytes: None,
        })
        .collect();
    (w, queue, id)
}

#[tokio::test]
async fn manual_retry_skips_completed_items_after_disconnect() {
    let (w, queue, id) = setup().await;
    let service = ManageReplica(w.deps.clone());
    StartBackup::new(w.deps.clone()).execute(id).await.unwrap();
    w.tasks.run_all().await;
    assert_eq!(w.deps.runs.list(id, 1).await.unwrap()[0].state, RunState::Done);
    let state = service.status(id).await.unwrap().unwrap();
    assert_eq!((state.sent, state.pending), (1, 2));
    assert_eq!(
        state.retry_at,
        Some(SystemTime::UNIX_EPOCH + NOW + Duration::from_secs(1800))
    );
    assert_eq!(w.notices.0.lock().unwrap()[0].code, "backup_replica_failed");
    *queue.offline.lock().unwrap() = false;
    service.retry(id).await.unwrap();
    assert!(service.sending(id));
    assert_eq!(
        service.disable(id).await.unwrap_err().code(),
        Some("backup_already_running")
    );
    w.tasks.run_all().await;
    assert!(!service.sending(id));
    let state = service.status(id).await.unwrap().unwrap();
    assert_eq!((state.sent, state.pending, state.retry_at), (3, 0, None));
    assert_eq!(w.deps.runs.list(id, 10).await.unwrap().len(), 1);
}

#[tokio::test]
async fn schedule_retries_only_due_items_and_reports_expiration() {
    let (w, queue, id) = setup().await;
    *queue.offline.lock().unwrap() = false;
    w.engine.snapshots.lock().unwrap().remove(1);
    let scheduled = RunScheduled::new(w.deps.clone());
    assert_eq!(scheduled.execute().await.unwrap(), None);
    queue.defer(id, SystemTime::UNIX_EPOCH + NOW).await.unwrap();
    assert_eq!(scheduled.execute().await.unwrap(), Some(Started::Replica(id)));
    w.tasks.run_all().await;
    assert!(queue.pending.lock().unwrap().is_empty());
    assert_eq!(queue.sent.lock().unwrap().len(), 2);
    assert_eq!(w.notices.0.lock().unwrap()[0].code, "backup_replica_expired");
}
