#![allow(clippy::unwrap_used)]

use std::os::unix::fs::symlink;
use std::time::Duration;

use super::*;
use crate::disks::command::run_pinned;

fn volumes(tmp: &tempfile::TempDir) -> PathBuf {
    tmp.path().join("Volumes")
}

/// Where the held descriptor points now, as the kernel sees it.
fn held_at(dir: &PinnedDir) -> PathBuf {
    std::fs::read_link(format!("/proc/self/fd/{}", dir.fd().as_raw_fd())).unwrap()
}

#[tokio::test]
async fn claims_a_free_name() {
    let tmp = tempfile::tempdir().unwrap();
    let first = PinnedDir::claim(&volumes(&tmp), "Photos").await.unwrap();
    let second = PinnedDir::claim(&volumes(&tmp), "Photos").await.unwrap();
    assert_eq!(first.path(), volumes(&tmp).join("Photos"));
    assert_eq!(second.path(), volumes(&tmp).join("Photos 2"));
    assert!(second.path().is_dir());
    assert!(second.is_empty().await);
}

#[tokio::test]
async fn never_reuses_a_symlink() {
    let tmp = tempfile::tempdir().unwrap();
    std::fs::create_dir(volumes(&tmp)).unwrap();
    symlink("/etc", volumes(&tmp).join("Photos")).unwrap();
    let dir = PinnedDir::claim(&volumes(&tmp), "Photos").await.unwrap();
    assert_eq!(dir.path(), volumes(&tmp).join("Photos 2"));
}

#[tokio::test]
async fn refuses_a_symlinked_volumes_dir() {
    let tmp = tempfile::tempdir().unwrap();
    let outside = tmp.path().join("outside");
    std::fs::create_dir(&outside).unwrap();
    symlink(&outside, volumes(&tmp)).unwrap();
    assert!(PinnedDir::claim(&volumes(&tmp), "x").await.is_err());
    assert!(!outside.join("x").exists());
    std::fs::create_dir(outside.join("NAS")).unwrap();
    assert!(
        PinnedDir::reopen(&volumes(&tmp), &volumes(&tmp).join("NAS"))
            .await
            .is_none()
    );
}

#[tokio::test]
async fn the_held_folder_stays_put_when_its_path_is_swapped() {
    let tmp = tempfile::tempdir().unwrap();
    let dir = PinnedDir::claim(&volumes(&tmp), "Photos").await.unwrap();
    // What Files could do between the check and the mount.
    let moved = tmp.path().join("moved");
    std::fs::rename(volumes(&tmp), &moved).unwrap();
    let elsewhere = tmp.path().join("elsewhere");
    std::fs::create_dir_all(elsewhere.join("Photos")).unwrap();
    symlink(&elsewhere, volumes(&tmp)).unwrap();
    assert_eq!(held_at(&dir), moved.join("Photos"));
    // The child sees the held folder, not the path.
    std::fs::write(moved.join("Photos/marker"), "").unwrap();
    let out = run_pinned("ls", [CHILD_TARGET], Duration::from_secs(5), dir.fd())
        .await
        .unwrap();
    assert_eq!(String::from_utf8_lossy(&out.stdout).trim(), "marker");
    assert!(std::fs::read_dir(dir.proc_path()).unwrap().next().is_some());
}

#[tokio::test]
async fn reopens_only_plain_folders_directly_inside() {
    let tmp = tempfile::tempdir().unwrap();
    let v = volumes(&tmp);
    std::fs::create_dir_all(v.join("NAS")).unwrap();
    let dir = PinnedDir::reopen(&v, &v.join("NAS")).await.unwrap();
    assert!(dir.is_empty().await);
    std::fs::write(v.join("NAS/file"), "x").unwrap();
    assert!(!dir.is_empty().await);
    symlink("/etc", v.join("Link")).unwrap();
    assert!(PinnedDir::reopen(&v, &v.join("Link")).await.is_none());
    std::fs::create_dir_all(tmp.path().join("elsewhere")).unwrap();
    assert!(
        PinnedDir::reopen(&v, &tmp.path().join("elsewhere"))
            .await
            .is_none()
    );
    assert!(PinnedDir::reopen(&v, Path::new("/")).await.is_none());
    assert!(PinnedDir::reopen(&v, &v.join("NAS/..")).await.is_none());
}

#[tokio::test]
async fn removes_only_an_empty_folder_of_ours() {
    let tmp = tempfile::tempdir().unwrap();
    let v = volumes(&tmp);
    let dir = PinnedDir::claim(&v, "A").await.unwrap();
    dir.remove().await;
    assert!(!v.join("A").exists());
    std::fs::create_dir_all(v.join("B")).unwrap();
    std::fs::write(v.join("B/file"), "x").unwrap();
    remove_dir(&v, &v.join("B")).await;
    assert!(v.join("B/file").exists());
    let outside = tmp.path().join("C");
    std::fs::create_dir(&outside).unwrap();
    remove_dir(&v, &outside).await;
    assert!(outside.exists());
}

/// Only as root (CI containers, the Pi): a real `mount` on the held folder
/// after the path was swapped for a symlink lands on the held folder.
#[tokio::test]
async fn as_root_mount_lands_on_the_held_folder() {
    let tmp = tempfile::tempdir().unwrap();
    if std::os::unix::fs::MetadataExt::uid(&std::fs::metadata(tmp.path()).unwrap()) != 0 {
        return;
    }
    let v = volumes(&tmp);
    let dir = PinnedDir::claim(&v, "Photos").await.unwrap();
    let moved = tmp.path().join("moved");
    std::fs::rename(&v, &moved).unwrap();
    let elsewhere = tmp.path().join("elsewhere");
    std::fs::create_dir_all(elsewhere.join("Photos")).unwrap();
    symlink(&elsewhere, &v).unwrap();
    let args = [
        "--no-canonicalize",
        "-t",
        "tmpfs",
        "-o",
        "nosuid",
        "tmpfs",
        CHILD_TARGET,
    ];
    let out = run_pinned("mount", args, Duration::from_secs(10), dir.fd())
        .await
        .unwrap();
    assert_eq!(out.code, Some(0), "{}", out.stderr);
    let mounts = std::fs::read_to_string("/proc/self/mountinfo").unwrap();
    let landed = moved.join("Photos");
    assert!(mounts.contains(landed.to_str().unwrap()));
    assert!(!mounts.contains(elsewhere.to_str().unwrap()));
    let detached = crate::disks::detach::detach(&moved, &landed, true, Duration::from_secs(5)).await;
    assert_eq!(detached.unwrap(), crate::disks::detach::Detach::Done);
}
