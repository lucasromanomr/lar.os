//! Backup replica policy API over an in-memory connection.

use super::*;

#[derive(Default)]
pub(super) struct Drive(Mutex<Option<ReplicaStatus>>);

#[async_trait]
impl ReplicaStore for Drive {
    async fn status(&self, _: PlanId) -> Result<Option<ReplicaStatus>, DomainError> {
        Ok(self.0.lock().unwrap().clone())
    }
    async fn enable(&self, _: PlanId, drive: i64, keep: u16) -> Result<(), DomainError> {
        *self.0.lock().unwrap() = Some(ReplicaStatus {
            drive,
            name: "Connected".into(),
            folder: ReplicaFolder::from_key("abcdef0123456789abcdef0123456789")?,
            keep_last: keep,
            pending: 0,
            sent: 0,
            missed: 0,
            retry_at: None,
            last_sent: None,
        });
        Ok(())
    }
    async fn disable(&self, _: PlanId) -> Result<(), DomainError> {
        *self.0.lock().unwrap() = None;
        Ok(())
    }
    async fn due(&self, _: SystemTime) -> Result<Option<PlanId>, DomainError> {
        Ok(None)
    }
    async fn next(&self, _: PlanId) -> Result<Option<SnapshotId>, DomainError> {
        Ok(None)
    }
    async fn complete(&self, _: PlanId, _: &SnapshotId, _: Option<SystemTime>) -> Result<(), DomainError> {
        Ok(())
    }
    async fn defer(&self, _: PlanId, _: SystemTime) -> Result<(), DomainError> {
        Ok(())
    }
}

#[async_trait]
impl ReplicaTarget for Drive {
    async fn writable(&self, drive: i64) -> Result<(), DomainError> {
        if drive != 4 {
            return Err(DomainError::conflict("backup_drive_unavailable", "not writable"));
        }
        Ok(())
    }
    async fn send(&self, _: &BackupRepo, _: &SnapshotId, _: &ReplicaStatus) -> Result<(), DomainError> {
        Ok(())
    }
}

#[tokio::test]
async fn validates_replica_settings_and_keeps_the_password_private() {
    let app = app();
    let route = "/api/v1/backups/plans/1/replica";
    let input = json!({"settings":settings(),"folder":"Old","password":"a long secret phrase"});
    assert_eq!(call(&app, "GET", route, None).await.0, StatusCode::NOT_FOUND);
    call(&app, "POST", "/api/v1/backups/plans", Some(input)).await;
    assert_eq!(call(&app, "GET", route, None).await.1, Value::Null);
    for (drive, keep, code) in [
        (1, 3, "backup_drive_unavailable"),
        (4, 0, "backup_replica_retention"),
    ] {
        let body = json!({"driveId":drive,"keepLast":keep});
        assert_eq!(call(&app, "PUT", route, Some(body)).await.1["code"], code);
    }
    let body = json!({"driveId":4,"keepLast":3});
    assert_eq!(
        call(&app, "PUT", route, Some(body)).await.0,
        StatusCode::NO_CONTENT
    );
    let (_, status) = call(&app, "GET", route, None).await;
    assert_eq!(status["driveName"], "Connected");
    assert_eq!(status["keepLast"], 3);
    assert!(!status.to_string().contains("secret"));
    assert_eq!(
        call(&app, "POST", &format!("{route}/retry"), None).await.0,
        StatusCode::ACCEPTED
    );
    assert_eq!(call(&app, "DELETE", route, None).await.0, StatusCode::NO_CONTENT);
    assert_eq!(call(&app, "GET", route, None).await.1, Value::Null);
}
