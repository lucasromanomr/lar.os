//! Only exact, eligible snapshot IDs can start a trial.

use super::*;

#[tokio::test]
async fn test_app_rejects_short_ids_and_other_subjects() {
    let app = app();
    let body = json!({ "settings": settings(), "folder": "Old", "password": "a long secret phrase" });
    let (created, _) = call(&app, "POST", "/api/v1/backups/plans", Some(body)).await;
    assert_eq!(created, StatusCode::CREATED);
    for (id, expected) in [
        ("aabbccdd", StatusCode::NOT_FOUND),
        ("abcdef0123456789", StatusCode::BAD_REQUEST),
        ("aabbccddeeff0011", StatusCode::NO_CONTENT),
    ] {
        let uri = format!("/api/v1/backups/plans/1/snapshots/{id}/test-app");
        let (status, response) = call(&app, "POST", &uri, None).await;
        assert_eq!(status, expected, "{response}");
        assert!(!response.to_string().contains("secret"));
    }
}
