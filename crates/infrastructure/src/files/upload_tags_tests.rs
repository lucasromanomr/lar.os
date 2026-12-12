//! A real publication with extended attributes, including a bad rule and view isolation.

use super::*;
use crate::files::XattrTagStore;
use bytes::Bytes;
use futures_util::stream;
use lar_domain::files::{ByteStream, FileStore, TagStore};

fn body() -> ByteStream {
    ByteStream::new(stream::iter([Ok(Bytes::from_static(b"finished"))]))
}

#[tokio::test]
async fn upload_tags_apply_once_on_publication_without_changing_other_folders() {
    let tmp = tempfile::tempdir().unwrap();
    let regular = LocalFileStore::open(tmp.path()).unwrap();
    let store = regular.for_uploads(Some(UploadTagScope::Owner));
    let tags = XattrTagStore::open(tmp.path()).unwrap();
    let root = RelativePath::root();
    let docs = RelativePath::parse("Docs").unwrap();
    regular.create_dir(&docs).await.unwrap();
    let rules = UploadTagRules::parse([("pdf", "blue")]).unwrap();
    store.replace_rules(&root, &rules).await.unwrap();
    assert_eq!(store.rules(&root).await.unwrap(), rules);
    let name = FileName::parse("a.PDF").unwrap();
    store.upload(&root, &name, false, body()).await.unwrap();
    let path = root.child(&name);
    assert_eq!(
        tags.tags_in(&root).await.unwrap(),
        [("a.PDF".into(), Tags::from_stored("blue"))]
    );
    tags.set(&path, &Tags::from_stored("red")).await.unwrap();
    store.upload(&root, &name, true, body()).await.unwrap();
    assert_eq!(tags.tags_in(&root).await.unwrap()[0].1.to_stored(), "red,blue");
    store.upload(&docs, &name, false, body()).await.unwrap();
    assert!(tags.tags_in(&docs).await.unwrap().is_empty());
    store
        .replace_rules(&root, &UploadTagRules::default())
        .await
        .unwrap();
    assert_eq!(store.rules(&root).await.unwrap(), UploadTagRules::default());
    assert_eq!(tags.tags_in(&root).await.unwrap()[0].1.to_stored(), "red,blue");
}

#[tokio::test]
async fn upload_tags_do_not_cross_accounts_aliases_or_shared_roots() {
    let tmp = tempfile::tempdir().unwrap();
    let base = LocalFileStore::open(tmp.path()).unwrap();
    let owner = base.for_uploads(Some(UploadTagScope::Owner));
    let member = base.for_uploads(Some(UploadTagScope::Member(42)));
    let dir = RelativePath::parse("Users").unwrap();
    let alias = RelativePath::parse("Alias").unwrap();
    base.create_dir(&dir).await.unwrap();
    std::os::unix::fs::symlink("Users", tmp.path().join("Alias")).unwrap();
    let rules = UploadTagRules::parse([("pdf", "green")]).unwrap();
    assert!(matches!(owner.rules(&dir).await, Err(DomainError::Forbidden)));
    assert!(matches!(
        owner.replace_rules(&alias, &rules).await,
        Err(DomainError::Forbidden)
    ));
    let root = RelativePath::root();
    member.replace_rules(&root, &rules).await.unwrap();
    let other = base.for_uploads(Some(UploadTagScope::Member(43)));
    assert!(other.rules(&root).await.unwrap().entries().is_empty());
    assert!(owner.rules(&root).await.unwrap().entries().is_empty());
    assert!(matches!(base.rules(&root).await, Err(DomainError::Forbidden)));
    assert!(matches!(
        base.replace_rules(&root, &rules).await,
        Err(DomainError::Forbidden)
    ));
}

#[tokio::test]
async fn upload_tags_keep_completed_data_even_when_the_rule_cannot_be_read() {
    let tmp = tempfile::tempdir().unwrap();
    let scope = UploadTagScope::Owner;
    let store = LocalFileStore::open(tmp.path()).unwrap().for_uploads(Some(scope));
    directory(tmp.path())
        .unwrap()
        .set_xattr(key(scope), b"broken")
        .unwrap();
    let name = FileName::parse("bill.pdf").unwrap();
    store
        .upload(&RelativePath::root(), &name, false, body())
        .await
        .unwrap();
    assert_eq!(std::fs::read(tmp.path().join("bill.pdf")).unwrap(), b"finished");
}
