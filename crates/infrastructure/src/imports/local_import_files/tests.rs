#![allow(clippy::unwrap_used)]

use std::fs;
use std::os::unix::fs::symlink;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use super::*;

fn p(raw: &str) -> RelativePath {
    RelativePath::parse(raw).unwrap()
}

fn op(source: &str, target: &str, size: u64) -> CopyOp {
    CopyOp {
        source: p(source),
        target: p(target),
        size,
        modified: UNIX_EPOCH + Duration::from_secs(1_600_000_000),
    }
}

struct Fx {
    _tmp: tempfile::TempDir,
    root: PathBuf,
    files: LocalImportFiles,
}

fn fx() -> Fx {
    let tmp = tempfile::tempdir().unwrap();
    let root = tmp.path().join("root");
    fs::create_dir_all(root.join("Volumes/Card/DCIM")).unwrap();
    fs::create_dir_all(root.join("Photos")).unwrap();
    fs::write(root.join("Volumes/Card/DCIM/a.jpg"), vec![7u8; 600 * 1024]).unwrap();
    let files = LocalImportFiles::open(&root).unwrap();
    let root = fs::canonicalize(&root).unwrap();
    Fx {
        _tmp: tmp,
        root,
        files,
    }
}

fn leftovers(dir: &Path) -> Vec<String> {
    fs::read_dir(dir)
        .unwrap()
        .map(|e| e.unwrap().file_name().into_string().unwrap())
        .filter(|n| n.starts_with(super::super::transfer::TEMP_PREFIX))
        .collect()
}

#[tokio::test]
async fn copies_into_new_date_folders_keeping_mtime() {
    let f = fx();
    let seen = AtomicU64::new(0);
    let o = op("Volumes/Card/DCIM/a.jpg", "Photos/2020/09/a.jpg", 600 * 1024);
    let done = f
        .files
        .transfer(&o, ImportMode::Copy, &CancelSignal::default(), &|n| {
            seen.fetch_add(n, Ordering::Relaxed);
        })
        .await
        .unwrap();
    assert_eq!(done, Transfer::Done);
    assert_eq!(seen.load(Ordering::Relaxed), 600 * 1024);
    let copied = f.root.join("Photos/2020/09/a.jpg");
    assert_eq!(fs::read(&copied).unwrap(), vec![7u8; 600 * 1024]);
    assert_eq!(fs::metadata(&copied).unwrap().modified().unwrap(), o.modified);
    assert!(f.root.join("Volumes/Card/DCIM/a.jpg").exists());
    assert!(leftovers(&f.root.join("Photos/2020/09")).is_empty());
    // Never overwrites: a second copy to the same name fails and leaves no temp file.
    let again = f
        .files
        .transfer(&o, ImportMode::Copy, &CancelSignal::default(), &|_| {})
        .await;
    assert!(matches!(again, Err(DomainError::Conflict(_))));
    assert!(leftovers(&f.root.join("Photos/2020/09")).is_empty());
}

#[tokio::test]
async fn move_deletes_the_source_after_the_copy() {
    let f = fx();
    let o = op("Volumes/Card/DCIM/a.jpg", "Photos/a.jpg", 600 * 1024);
    f.files
        .transfer(&o, ImportMode::Move, &CancelSignal::default(), &|_| {})
        .await
        .unwrap();
    assert!(f.root.join("Photos/a.jpg").exists());
    assert!(!f.root.join("Volumes/Card/DCIM/a.jpg").exists());
}

#[tokio::test]
async fn move_keeps_a_source_replaced_during_the_copy() {
    let f = fx();
    let source = f.root.join("Volumes/Card/DCIM/a.jpg");
    let upload = f.root.join("Volumes/Card/DCIM/upload.part");
    fs::write(&upload, "new").unwrap();
    let o = op("Volumes/Card/DCIM/a.jpg", "Photos/a.jpg", 600 * 1024);
    // An upload atomically takes the source's name after the first chunk.
    let result = f
        .files
        .transfer(&o, ImportMode::Move, &CancelSignal::default(), &|_| {
            let _ = fs::rename(&upload, &source);
        })
        .await;
    assert!(matches!(result, Err(DomainError::Conflict(_))));
    assert_eq!(fs::read(&source).unwrap(), b"new");
    assert_eq!(
        fs::read(f.root.join("Photos/a.jpg")).unwrap(),
        vec![7u8; 600 * 1024]
    );
}

#[tokio::test]
async fn cancel_midway_leaves_no_temp_file() {
    let f = fx();
    let cancel = CancelSignal::default();
    let trigger = cancel.clone();
    let o = op("Volumes/Card/DCIM/a.jpg", "Photos/a.jpg", 600 * 1024);
    // Cancel after the first chunk, from the progress callback.
    let done = f
        .files
        .transfer(&o, ImportMode::Move, &cancel, &|_| trigger.cancel())
        .await
        .unwrap();
    assert_eq!(done, Transfer::Cancelled);
    assert!(!f.root.join("Photos/a.jpg").exists());
    assert!(leftovers(&f.root.join("Photos")).is_empty());
    assert!(
        f.root.join("Volumes/Card/DCIM/a.jpg").exists(),
        "a cancelled move keeps the source"
    );
}

#[tokio::test]
async fn symlinks_are_never_followed_or_escaped() {
    let f = fx();
    let outside = f.root.parent().unwrap().join("outside");
    fs::create_dir_all(&outside).unwrap();
    fs::write(outside.join("secret"), "s").unwrap();
    symlink(outside.join("secret"), f.root.join("Volumes/Card/link.jpg")).unwrap();
    symlink(&outside, f.root.join("Photos/out")).unwrap();
    let link = op("Volumes/Card/link.jpg", "Photos/link.jpg", 1);
    assert!(
        f.files
            .transfer(&link, ImportMode::Copy, &CancelSignal::default(), &|_| {})
            .await
            .is_err()
    );
    let escape = op("Volumes/Card/DCIM/a.jpg", "Photos/out/a.jpg", 1);
    let err = f
        .files
        .transfer(&escape, ImportMode::Copy, &CancelSignal::default(), &|_| {})
        .await;
    assert!(matches!(err, Err(DomainError::Forbidden)));
    assert!(!outside.join("a.jpg").exists());
}

#[tokio::test]
async fn duplicate_test_and_sizes() {
    let f = fx();
    let big = vec![1u8; 300 * 1024];
    let mut other = big.clone();
    other[150 * 1024] = 2; // differs only in the middle: not seen by the quick test
    let mut tail = big.clone();
    *tail.last_mut().unwrap() = 3;
    fs::write(f.root.join("Photos/same.jpg"), &big).unwrap();
    fs::write(f.root.join("Photos/middle.jpg"), &other).unwrap();
    fs::write(f.root.join("Photos/tail.jpg"), &tail).unwrap();
    fs::write(f.root.join("Volumes/Card/b.jpg"), &big).unwrap();
    let src = p("Volumes/Card/b.jpg");
    assert!(f.files.same_content(&src, &p("Photos/same.jpg")).await.unwrap());
    assert!(f.files.same_content(&src, &p("Photos/middle.jpg")).await.unwrap());
    assert!(!f.files.same_content(&src, &p("Photos/tail.jpg")).await.unwrap());
    assert_eq!(
        f.files.size_of(&p("Photos/same.jpg")).await.unwrap(),
        Some(300 * 1024)
    );
    assert_eq!(f.files.size_of(&p("Photos/none.jpg")).await.unwrap(), None);
    assert_eq!(f.files.size_of(&p("Photos/2099/01/x.jpg")).await.unwrap(), None);
}

#[tokio::test]
async fn check_refuses_a_destination_inside_the_source() {
    let f = fx();
    assert!(f.files.check(&p("Volumes/Card"), &p("Photos")).await.is_ok());
    symlink(f.root.join("Volumes/Card/DCIM"), f.root.join("Photos/cam")).unwrap();
    let err = f.files.check(&p("Volumes/Card"), &p("Photos/cam")).await;
    assert!(matches!(err, Err(DomainError::Invalid(_))));
    assert!(f.files.check(&p("Volumes/Nope"), &p("Photos")).await.is_err());
    let scanned = f
        .files
        .scan(&p("Volumes/Card"), true, &CancelSignal::default())
        .await
        .unwrap();
    assert_eq!(scanned.len(), 1);
    assert!(scanned[0].modified > SystemTime::UNIX_EPOCH);
}
