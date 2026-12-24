//! Integration tests against real restic (`scripts/ci.sh backups`).

use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};

use lar_domain::apps::AppId;
use lar_domain::backups::*;
use lar_domain::files::RelativePath;

use super::ResticEngine;

#[path = "restic_single_file_tests.rs"]
mod single_file;

#[path = "restic_protection_tests.rs"]
mod protection;

fn rel(p: &str) -> RelativePath {
    RelativePath::parse(p).unwrap()
}

fn repo(folder: &str) -> BackupRepo {
    let mut secret = [0; 16];
    getrandom::fill(&mut secret).unwrap();
    let password = format!("{:032x}", u128::from_be_bytes(secret));
    BackupRepo {
        folder: rel(folder),
        password: BackupPassword::parse(&password).unwrap(),
    }
}

fn restic_program() -> PathBuf {
    let search = std::env::var_os("PATH").expect("the restic tests need PATH");
    std::env::split_paths(&search)
        .map(|dir| dir.join("restic"))
        .find(|candidate| {
            candidate
                .metadata()
                .is_ok_and(|m| m.is_file() && m.permissions().mode() & 0o111 != 0)
        })
        .expect("install restic before running the backup integration tests")
        .canonicalize()
        .expect("resolve the restic executable")
}

async fn engine(root: &Path) -> ResticEngine {
    let engine = ResticEngine::new(
        restic_program(),
        root.to_path_buf(),
        root.join(".cache"),
        root.join(".scratch"),
    );
    assert!(engine.available().await, "restic version must succeed");
    engine
}

#[tokio::test]
#[ignore = "requires restic"]
async fn creates_opens_and_refuses_folders() {
    let dir = tempfile::tempdir().unwrap();
    let engine = engine(dir.path()).await;
    let good = repo("Backups");
    assert_eq!(engine.open_or_init(&good).await.unwrap(), RepoOpening::Created);
    assert_eq!(engine.open_or_init(&good).await.unwrap(), RepoOpening::Opened);
    let wrong = repo("Backups");
    assert_eq!(
        engine.open_or_init(&wrong).await.unwrap_err().code(),
        Some("backup_wrong_password")
    );
    std::fs::create_dir_all(dir.path().join("Photos")).unwrap();
    std::fs::write(dir.path().join("Photos/a.jpg"), "x").unwrap();
    let busy = repo("Photos");
    assert_eq!(
        engine.open_or_init(&busy).await.unwrap_err().code(),
        Some("backup_folder_not_empty")
    );
}

#[tokio::test]
#[ignore = "requires restic"]
async fn prepares_a_verified_settings_copy_outside_the_files_root() {
    let program = restic_program();
    let dir = tempfile::tempdir().unwrap();
    let files = dir.path().join("files");
    let data = dir.path().join("old server");
    let cache = dir.path().join("new-server/cache");
    std::fs::create_dir(&files).unwrap();
    std::fs::create_dir_all(data.join("backup-staging")).unwrap();
    std::fs::write(data.join("backup-staging/lar.db"), "consistent backup").unwrap();
    std::fs::write(data.join("other-secret"), "not needed").unwrap();
    let engine = ResticEngine::new(
        program.clone(),
        files.clone(),
        cache.join("restic"),
        cache.join("restore-test"),
    );
    assert!(engine.available().await, "restic version must succeed");
    let r = repo("Backups");
    engine.open_or_init(&r).await.unwrap();
    engine.copy(&r, &Subject::System, &[data], &[]).await.unwrap();
    let snapshot = engine.snapshots(&r).await.unwrap().pop().unwrap();
    let prepared = engine.prepare_settings_recovery(&r, &snapshot).await.unwrap();
    assert!(prepared.starts_with(cache.join("recovery")));
    assert!(!prepared.starts_with(&files));
    assert_eq!(std::fs::read_to_string(&prepared).unwrap(), "consistent backup");
    assert_eq!(
        std::fs::metadata(&prepared).unwrap().permissions().mode() & 0o777,
        0o600
    );
    assert_eq!(std::fs::read_dir(prepared.parent().unwrap()).unwrap().count(), 1);
    let exposed = ResticEngine::new(
        program,
        files.clone(),
        cache.join("restic"),
        files.join("restore-test"),
    );
    let failure = exposed
        .prepare_settings_recovery(&r, &snapshot)
        .await
        .unwrap_err();
    assert_eq!(failure.code(), Some("backup_recovery_private_folder"));
}

#[tokio::test]
#[ignore = "requires restic"]
async fn copies_lists_thins_and_restores() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path().canonicalize().unwrap();
    let engine = engine(&root).await;
    let r = repo("Backups");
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
    let missing = SnapshotId::parse("00000000").unwrap();
    assert!(engine.restore_to(&r, &missing, &target).await.is_err());
    assert_eq!(std::fs::read_dir(root.join("Restored")).unwrap().count(), 0);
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

/// Whether a finished lock is there. A restic killed while still writing one leaves a
/// `<id>-tmp-<n>` file instead, which no restic command reads or removes.
fn has_lock(locks: &std::path::Path) -> bool {
    std::fs::read_dir(locks)
        .unwrap()
        .any(|entry| !entry.unwrap().file_name().to_string_lossy().contains("-tmp-"))
}

/// A `restic check` killed half way leaves its exclusive lock; the next command clears it.
#[tokio::test]
#[ignore = "requires restic"]
async fn a_lock_left_by_a_killed_restic_does_not_stop_the_next_run() {
    let dir = tempfile::tempdir().unwrap();
    let engine = engine(dir.path()).await;
    let repo = repo("Backups");
    engine.open_or_init(&repo).await.unwrap();
    let docs = dir.path().join("Documents");
    std::fs::create_dir_all(&docs).unwrap();
    std::fs::write(docs.join("a.txt"), "hello").unwrap();
    let subject = Subject::Folder(rel("Documents"));
    engine
        .copy(&repo, &subject, std::slice::from_ref(&docs), &[])
        .await
        .unwrap();

    let locks = dir.path().join("Backups/locks");
    let restic = engine.restic(&repo, dir.path().join("Backups"));
    // Killed as soon as its lock shows up; a check too quick to catch is tried again.
    for _ in 0..50 {
        let mut check = restic.command(&["check", "--read-data"]).spawn().unwrap();
        while !has_lock(&locks) && check.try_wait().unwrap().is_none() {
            tokio::time::sleep(std::time::Duration::from_millis(1)).await;
        }
        check.kill().await.unwrap();
        if has_lock(&locks) {
            break;
        }
    }
    assert!(has_lock(&locks), "no lock left");

    engine
        .copy(&repo, &subject, std::slice::from_ref(&docs), &[])
        .await
        .unwrap();
    engine.thin(&repo, &Retention::default()).await.unwrap();
    assert!(!has_lock(&locks));
}

#[tokio::test]
#[ignore = "requires restic"]
async fn tests_restores_and_finds_damage() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path().canonicalize().unwrap();
    let engine = engine(&root).await;
    let r = repo("Backups");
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
        // Restic can write read-only packs. Make the test fixture writable before injecting damage.
        let permissions = std::fs::metadata(&pack).unwrap().permissions();
        std::fs::set_permissions(&pack, std::fs::Permissions::from_mode(permissions.mode() | 0o200)).unwrap();
        std::fs::write(&pack, bytes).unwrap();
        std::fs::set_permissions(&pack, permissions).unwrap();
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

#[test]
fn exclude_patterns_quote_glob_characters() {
    assert_eq!(
        super::literal_pattern(std::path::Path::new("/DATA/backup[1]*?")),
        r"/DATA/backup\[1\]\*\?"
    );
}

#[path = "replica_integration.rs"]
mod replica_integration;

#[tokio::test]
async fn availability_uses_the_backup_environment_and_requires_a_successful_version() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    let fake = root.join("restic");
    let engine = ResticEngine::new(
        fake.clone(),
        root.to_owned(),
        root.join("cache"),
        root.join("scratch"),
    );
    assert!(!engine.available().await);
    let script = r#"#!/bin/sh
test "$1" = version && test "$PATH" = /usr/local/sbin:/usr/local/bin:/usr/sbin:/usr/bin:/sbin:/bin && test -z "$RESTIC_PASSWORD"
"#;
    std::fs::write(&fake, script).unwrap();
    std::fs::set_permissions(&fake, std::fs::Permissions::from_mode(0o700)).unwrap();
    assert!(engine.available().await);
    std::fs::write(&fake, "#!/bin/sh\nexit 1\n").unwrap();
    assert!(!engine.available().await);
}
