//! Exercise real database writes, file publication and concurrent visitors.
use std::os::unix::fs::{PermissionsExt, symlink};
use std::time::{SystemTime, UNIX_EPOCH};

use super::*;
use futures_util::stream;
use lar_domain::file_requests::incoming_name;
use tempfile::TempDir;

fn token() -> ShareToken {
    ShareToken::from_bytes([1; 32])
}

async fn setup() -> (TempDir, SqliteFileRequests, FileRequest) {
    let dir = tempfile::tempdir().unwrap();
    let store = SqliteFileRequests::new(crate::db::memory().await.unwrap(), dir.path());
    let limits = Limits {
        total: 10,
        per_file: 6,
        lifetime: 600,
    };
    let now = SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_secs();
    let r = store
        .create(&token(), limits, i64::try_from(now).unwrap() + 600)
        .await
        .unwrap();
    (dir, store, r)
}

fn send<'a>(
    s: &'a SqliteFileRequests,
    r: &'a FileRequest,
    size: i64,
    text: &'static str,
) -> impl Future<Output = Result<(), DomainError>> + 'a {
    s.deliver(
        r,
        incoming_name("note.txt").unwrap(),
        size,
        ByteStream::new(stream::once(async move { Ok(text.into()) })),
    )
}

#[tokio::test]
async fn upload_tags_on_a_private_inbox_apply_before_publication() {
    use crate::files::{LocalFileStore, XattrTagStore};
    use lar_domain::files::{RelativePath, TagStore, UploadTagRules, UploadTagScope, UploadTagStore};

    let (dir, store, request) = setup().await;
    let folder = RelativePath::root().child(&request.folder);
    let files = LocalFileStore::open(dir.path())
        .unwrap()
        .for_uploads(Some(UploadTagScope::Owner));
    let rules = UploadTagRules::parse([("txt", "green")]).unwrap();
    files.replace_rules(&folder, &rules).await.unwrap();
    send(&store, &request, 3, "abc").await.unwrap();
    let tags = XattrTagStore::open(dir.path())
        .unwrap()
        .tags_in(&folder)
        .await
        .unwrap();
    assert_eq!(tags.len(), 1);
    assert!(tags[0].0.ends_with("-note.txt"));
    assert_eq!(tags[0].1.to_stored(), "green");
}

#[tokio::test]
async fn two_guests_can_send_the_same_name_without_overwriting() {
    let (dir, s, r) = setup().await;
    let (a, b) = tokio::join!(send(&s, &r, 4, "abcd"), send(&s, &r, 6, "123456"));
    a.unwrap();
    b.unwrap();
    let path = dir.path().join(r.folder.as_str());
    assert_eq!(std::fs::metadata(&path).unwrap().permissions().mode() & 0o077, 0);
    let mut contents = std::fs::read_dir(&path)
        .unwrap()
        .map(|item| {
            let item = item.unwrap();
            assert!(item.file_name().to_str().unwrap().ends_with("-note.txt"));
            std::fs::read_to_string(item.path()).unwrap()
        })
        .collect::<Vec<_>>();
    contents.sort();
    assert_eq!(contents, ["123456", "abcd"]);
    let owner = s.list().await.unwrap().pop().unwrap();
    assert_eq!((owner.used, owner.received), (10, 2));
    assert!(send(&s, &r, 1, "x").await.is_err());
    s.revoke(r.id).await.unwrap();
    assert!(s.find(&token()).await.is_err());
    assert_eq!(std::fs::read_dir(path).unwrap().count(), 2);
}

#[tokio::test]
async fn simultaneous_sends_never_overrun_the_sql_budget() {
    let (dir, s, r) = setup().await;
    let (a, b) = tokio::join!(send(&s, &r, 6, "abcdef"), send(&s, &r, 6, "123456"));
    assert_ne!(a.is_ok(), b.is_ok());
    assert_eq!(s.find(&token()).await.unwrap().used, 6);
    assert_eq!(
        std::fs::read_dir(dir.path().join(r.folder.as_str()))
            .unwrap()
            .count(),
        1
    );
}

#[tokio::test]
async fn never_publishes_partial_oversized_expired_or_revoked_uploads() {
    let (dir, s, r) = setup().await;
    assert!(send(&s, &r, 1, "long").await.is_err());
    assert!(send(&s, &r, 4, "x").await.is_err());
    assert!(send(&s, &r, 7, "1234567").await.is_err());
    assert_eq!(s.find(&token()).await.unwrap().used, 0);
    sqlx::query("UPDATE file_requests SET expires_at=0")
        .execute(&s.db)
        .await
        .unwrap();
    assert!(send(&s, &r, 1, "x").await.is_err());
    s.revoke(r.id).await.unwrap();
    assert!(send(&s, &r, 1, "x").await.is_err());
    assert_eq!(
        std::fs::read_dir(dir.path().join(r.folder.as_str()))
            .unwrap()
            .count(),
        0
    );
}

#[tokio::test]
async fn cancelling_a_pending_stream_leaves_no_file_or_charge() {
    let (dir, s, r) = setup().await;
    let body = ByteStream::new(stream::pending());
    let pending = s.deliver(&r, incoming_name("test").unwrap(), 1, body);
    assert!(
        tokio::time::timeout(std::time::Duration::from_millis(100), pending)
            .await
            .is_err()
    );
    assert_eq!(
        std::fs::read_dir(dir.path().join(r.folder.as_str()))
            .unwrap()
            .count(),
        0
    );
    assert_eq!(s.find(&token()).await.unwrap().used, 0);
}

#[tokio::test]
async fn a_replaced_inbox_cannot_redirect_writes() {
    let (dir, s, r) = setup().await;
    let path = dir.path().join(r.folder.as_str());
    let target = tempfile::tempdir().unwrap();
    std::fs::rename(&path, dir.path().join("previous")).unwrap();
    symlink(target.path(), &path).unwrap();
    assert!(send(&s, &r, 1, "x").await.is_err());
    assert_eq!(std::fs::read_dir(target.path()).unwrap().count(), 0);
    std::fs::remove_file(&path).unwrap();
    std::fs::create_dir(&path).unwrap();
    assert!(send(&s, &r, 1, "x").await.is_err());
}
