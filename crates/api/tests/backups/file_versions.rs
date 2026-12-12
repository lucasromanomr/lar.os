//! Previous versions share the administrator-only backup routes.
use super::*;
use axum::http::Method;
use lar_api::auth::member_may;

#[async_trait]
impl FileArchive for World {
    async fn versions(
        &self,
        repo: &BackupRepo,
        path: &RelativePath,
    ) -> Result<Vec<FileVersion>, DomainError> {
        assert_eq!(repo.folder.as_str(), "Old");
        assert_eq!(path.as_str(), "Documents/a+b");
        Ok(vec![FileVersion {
            snapshot: SnapshotId::parse("abcd0011").unwrap(),
            time: SystemTime::UNIX_EPOCH,
            size_bytes: 5,
        }])
    }

    async fn restore_file(
        &self,
        _: &BackupRepo,
        id: &SnapshotId,
        path: &RelativePath,
    ) -> Result<RelativePath, DomainError> {
        assert_eq!(path.as_str(), "Documents/a+b");
        assert_eq!(id.as_str(), "abcd0011");
        RelativePath::parse("Restored abcd0011 abc/a+b")
    }
}

#[tokio::test]
async fn file_versions_only_expose_one_files_metadata_and_relative_copy_path() {
    let app = app();
    let body = json!({ "settings": settings(), "folder": "Old", "password": "a long secret phrase" });
    let (status, _) = call(&app, "POST", "/api/v1/backups/plans", Some(body)).await;
    assert_eq!(status, StatusCode::CREATED);
    let list = "/api/v1/backups/plans/1/versions";
    let copy = "/api/v1/backups/plans/1/snapshots/abcd0011/file";
    assert!(!member_may(&Method::GET, list));
    assert!(!member_may(&Method::POST, copy));
    let (status, rows) = call(&app, "GET", &format!("{list}?path=Documents%2Fa%2Bb"), None).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(
        rows,
        json!([{"time":"1970-01-01T00:00:00Z","sizeBytes":5,"snapshot":"abcd0011"}])
    );
    let (status, path) = call(&app, "POST", copy, Some(json!({"path":"Documents/a+b"}))).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(path, "Restored abcd0011 abc/a+b");

    for invalid in ["", "../secret", "/etc/secret"] {
        let result = call(&app, "POST", copy, Some(json!({"path":invalid}))).await;
        assert_eq!(result.0, StatusCode::BAD_REQUEST);
    }
    let denied = call(&app, "GET", &format!("{list}?path=Old/config"), None).await;
    assert_eq!(denied.0, StatusCode::FORBIDDEN);
}
