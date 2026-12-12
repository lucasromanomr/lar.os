//! End-to-end recovery of a single regular file with real restic.

use super::*;
use lar_domain::DomainError;

#[tokio::test]
#[ignore = "requires restic"]
async fn file_versions_restore_only_one_literal_file_and_preserve_newer_data() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path().canonicalize().unwrap();
    let engine = engine(&root).await;
    let repo = repo("backup", "a secret test phrase");
    engine.open_or_init(&repo).await.unwrap();
    let base = root.join("docs");
    let path = RelativePath::parse("docs/r[1]*?.bin").unwrap();
    let source = root.join(path.as_str());
    let subject = Subject::Folder(RelativePath::parse("docs").unwrap());
    std::fs::create_dir(&base).unwrap();
    std::fs::write(base.join("r1abc.bin"), b"other").unwrap();
    let missing = engine
        .copy(&repo, &subject, std::slice::from_ref(&base), &[])
        .await
        .unwrap();
    let original = [0, 255, 0, 128, 13, 255];
    std::fs::write(&source, original).unwrap();
    let chosen = engine
        .copy(&repo, &subject, std::slice::from_ref(&base), &[])
        .await
        .unwrap();
    let wrong = engine.copy(&repo, &Subject::System, &[base], &[]).await.unwrap();
    std::fs::write(&source, b"updated").unwrap();
    let versions = engine.versions(&repo, &path).await.unwrap();
    assert_eq!(versions.len(), 1);
    assert_eq!(versions[0].snapshot, chosen.snapshot);
    assert_eq!(versions[0].size_bytes, 6);

    for id in [missing.snapshot, wrong.snapshot] {
        assert!(matches!(
            engine.restore_file(&repo, &id, &path).await,
            Err(DomainError::NotFound(_))
        ));
    }
    let copy = engine.restore_file(&repo, &chosen.snapshot, &path).await.unwrap();
    let output = root.join(copy.as_str());
    assert_eq!(std::fs::read(&source).unwrap(), b"updated");
    assert_eq!(std::fs::read(&output).unwrap(), original);
    assert_eq!(std::fs::read_dir(output.parent().unwrap()).unwrap().count(), 1);
    let alias = RelativePath::parse("alias").unwrap();
    std::os::unix::fs::symlink(source, root.join("alias")).unwrap();
    assert!(matches!(
        engine.versions(&repo, &alias).await,
        Err(DomainError::Forbidden)
    ));
}
