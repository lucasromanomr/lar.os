//! The restic engine against the real program; skipped where restic is missing.

use std::path::{Path, PathBuf};

use lar_domain::apps::AppId;
use lar_domain::backups::*;
use lar_domain::files::RelativePath;

use super::ResticEngine;

fn rel(p: &str) -> RelativePath {
    RelativePath::parse(p).unwrap()
}

fn repo(folder: &str, password: &str) -> BackupRepo {
    BackupRepo {
        folder: rel(folder),
        password: BackupPassword::parse(password).unwrap(),
    }
}

async fn engine(root: &Path) -> Option<ResticEngine> {
    let engine = ResticEngine::new(
        "restic".into(),
        root.to_path_buf(),
        root.join(".cache"),
        root.join(".scratch"),
    );
    engine.available().await.then_some(engine)
}

#[tokio::test]
async fn creates_opens_and_refuses_folders() {
    let dir = tempfile::tempdir().unwrap();
    let Some(engine) = engine(dir.path()).await else {
        return;
    };
    let good = repo("Backups", "a long secret phrase");
    assert_eq!(engine.open_or_init(&good).await.unwrap(), RepoOpening::Created);
    assert_eq!(engine.open_or_init(&good).await.unwrap(), RepoOpening::Opened);
    let wrong = repo("Backups", "another long phrase");
    assert_eq!(
        engine.open_or_init(&wrong).await.unwrap_err().code(),
        Some("backup_wrong_password")
    );
    std::fs::create_dir_all(dir.path().join("Photos")).unwrap();
    std::fs::write(dir.path().join("Photos/a.jpg"), "x").unwrap();
    let busy = repo("Photos", "a long secret phrase");
    assert_eq!(
        engine.open_or_init(&busy).await.unwrap_err().code(),
        Some("backup_folder_not_empty")
    );
}

#[tokio::test]
async fn copies_lists_thins_and_restores() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path().canonicalize().unwrap();
    let Some(engine) = engine(&root).await else {
        return;
    };
    let r = repo("Backups", "a long secret phrase");
    engine.open_or_init(&r).await.unwrap();
    let app_dir: PathBuf = root.join("AppData/a");
    std::fs::create_dir_all(app_dir.join("cache")).unwrap();
    std::fs::write(app_dir.join("db.txt"), "v1").unwrap();
    std::fs::write(app_dir.join("cache/tmp"), "junk").unwrap();
    let subject = Subject::App(AppId::parse("a").unwrap());

    let first = engine
        .copy(
            &r,
            &subject,
            std::slice::from_ref(&app_dir),
            &[app_dir.join("cache")],
        )
        .await
        .unwrap();
    assert!(first.added_bytes > 0);
    std::fs::write(app_dir.join("db.txt"), "v2").unwrap();
    std::fs::write(app_dir.join("new.txt"), "later").unwrap();
    engine
        .copy(&r, &subject, std::slice::from_ref(&app_dir), &[])
        .await
        .unwrap();

    let list = engine.snapshots(&r).await.unwrap();
    assert_eq!(list.len(), 2);
    assert_eq!(list[1].id, first.snapshot);
    assert_eq!(list[1].paths, vec![app_dir.display().to_string()]);

    // Into a folder of Files: nothing else changes.
    let target = rel("Restored/a");
    engine.restore_to(&r, &first.snapshot, &target).await.unwrap();
    let restored = root.join("Restored/a").join(app_dir.strip_prefix("/").unwrap());
    assert_eq!(std::fs::read_to_string(restored.join("db.txt")).unwrap(), "v1");
    assert!(!restored.join("cache").exists());
    let again = engine.restore_to(&r, &first.snapshot, &target).await.unwrap_err();
    assert_eq!(again.code(), Some("backup_restore_exists"));

    // In place: exactly the old content, the current one kept aside.
    engine
        .restore_in_place(&r, &first.snapshot, std::slice::from_ref(&app_dir), "S")
        .await
        .unwrap();
    assert_eq!(std::fs::read_to_string(app_dir.join("db.txt")).unwrap(), "v1");
    assert!(!app_dir.join("new.txt").exists());
    assert!(root.join("AppData/a.before-restore-S/new.txt").exists());

    engine
        .thin(&r, &Retention::new(1, 0, 0, 0).unwrap())
        .await
        .unwrap();
    assert_eq!(engine.snapshots(&r).await.unwrap().len(), 1);
}

#[tokio::test]
async fn tests_restores_and_finds_damage() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path().canonicalize().unwrap();
    let Some(engine) = engine(&root).await else {
        return;
    };
    let r = repo("Backups", "a long secret phrase");
    engine.open_or_init(&r).await.unwrap();
    let docs = root.join("Docs");
    std::fs::create_dir_all(&docs).unwrap();
    std::fs::write(docs.join("a.txt"), "some text worth keeping").unwrap();
    let copy = engine
        .copy(&r, &Subject::System, std::slice::from_ref(&docs), &[])
        .await
        .unwrap();

    engine.check(&r, 100).await.unwrap();
    engine.test_restore(&r, &copy.snapshot).await.unwrap();
    assert!(!root.join(".scratch").exists());

    // Damage every data pack: the full read finds it.
    for pack in walk(&root.join("Backups/data")) {
        let mut bytes = std::fs::read(&pack).unwrap();
        let middle = bytes.len() / 2;
        bytes[middle] ^= 0xff;
        std::fs::write(&pack, bytes).unwrap();
    }
    let err = engine.check(&r, 100).await.unwrap_err();
    assert_eq!(err.code(), Some("backup_repository_damaged"));
}

fn walk(dir: &Path) -> Vec<PathBuf> {
    let mut files = Vec::new();
    for entry in std::fs::read_dir(dir).unwrap() {
        let path = entry.unwrap().path();
        if path.is_dir() {
            files.extend(walk(&path));
        } else {
            files.push(path);
        }
    }
    files
}
