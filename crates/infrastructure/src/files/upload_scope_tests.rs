//! Verify isolation with actual metadata, partial files and scoped retries.
use super::*;
use bytes::Bytes;
use futures_util::stream;

fn part() -> ByteStream {
    ByteStream::new(stream::iter([Ok(Bytes::from_static(b"a"))]))
}

#[tokio::test]
async fn upload_scope_keeps_resumes_and_cancellation_in_the_starting_view() {
    let dir = tempfile::tempdir().unwrap();
    let owner = LocalUploadSessions::open(dir.path()).unwrap();
    let root = RelativePath::parse("Shared").unwrap();
    let view = owner.for_member(7, Some(31), &root);
    let id = view
        .create(UploadTarget {
            dir: RelativePath::root(),
            name: FileName::parse("report.pdf").unwrap(),
            size: 2,
            overwrite: true,
        })
        .await
        .unwrap()
        .id;
    view.append(&id, 0, part()).await.unwrap();
    for other in [
        owner.clone(),
        owner.for_member(7, None, &root),
        owner.for_member(7, Some(32), &root),
        owner.for_member(8, Some(31), &root),
        owner.for_member(7, Some(31), &RelativePath::root()),
    ] {
        assert!(matches!(other.get(&id).await, Err(DomainError::NotFound(_))));
        assert!(matches!(other.read(&id).await, Err(DomainError::NotFound(_))));
        assert!(matches!(
            other.append(&id, 1, part()).await,
            Err(DomainError::NotFound(_))
        ));
        other.remove(&id).await.unwrap();
    }
    let reopened = LocalUploadSessions::open(dir.path())
        .unwrap()
        .for_member(7, Some(31), &root);
    assert_eq!(reopened.get(&id).await.unwrap().received, 1);
    assert!(reopened.append(&id, 1, part()).await.unwrap().is_complete());
    reopened.remove(&id).await.unwrap();
    assert_eq!(std::fs::read_dir(dir.path()).unwrap().count(), 0);
}
