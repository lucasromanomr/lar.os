use super::*;
use lar_domain::disks::{DiskName, Partition, Transport};
use std::fs::{self, File};
use std::os::unix::fs::symlink;
use std::path::Path;
use std::time::{Duration, SystemTime};
use tempfile::{TempDir, tempdir};

fn rule() -> ArchiveRule {
    ArchiveRule::new("Media/Events", "USB", "ab-12", 7).unwrap()
}

fn fixture() -> (TempDir, PathBuf, PathBuf) {
    let tmp = tempdir().unwrap();
    let src = tmp.path().join("Media/Events");
    let dst = tmp.path().join("USB/LarOS Archive/Media/Events");
    fs::create_dir_all(&src).unwrap();
    fs::create_dir(tmp.path().join("USB")).unwrap();
    (tmp, src, dst)
}

fn run(tmp: &TempDir, days: u64) -> std::io::Result<ArchiveCounts> {
    let now = SystemTime::now() + Duration::from_secs(86_400 * days);
    tree::transfer(
        File::open(tmp.path())?,
        File::open(tmp.path().join("USB"))?,
        &rule(),
        now,
    )
}

#[test]
fn verifies_only_finished_files_and_never_overwrites() {
    let (tmp, src, dst) = fixture();
    fs::write(src.join("party.mov"), b"content").unwrap();
    fs::write(src.join("party.part"), b"partial").unwrap();
    fs::create_dir(src.join("appdata")).unwrap();
    fs::write(src.join("appdata/key"), b"secret").unwrap();
    symlink(tmp.path(), src.join("escape")).unwrap();
    fs::write(src.join("linked"), b"other").unwrap();
    fs::hard_link(src.join("linked"), src.join("link2")).unwrap();
    assert_eq!(run(&tmp, 6).unwrap().copied, 0);
    assert_eq!(run(&tmp, 8).unwrap().copied, 1);
    assert_eq!(fs::read(dst.join("party.mov")).unwrap(), b"content");
    assert_eq!(fs::read_dir(&dst).unwrap().count(), 1);
    assert_eq!(run(&tmp, 8).unwrap().existing, 1);
    fs::write(dst.join("party.mov"), b"changed").unwrap();
    assert!(run(&tmp, 8).is_err());
    assert_eq!(fs::read(dst.join("party.mov")).unwrap(), b"changed");
    assert_eq!(fs::read(src.join("party.mov")).unwrap(), b"content");
}

#[test]
fn stops_on_repositories_and_symlink_destinations() {
    let (tmp, src, dst) = fixture();
    fs::write(src.join("config"), b"config").unwrap();
    fs::create_dir(src.join("keys")).unwrap();
    assert!(run(&tmp, 8).is_err());
    fs::remove_dir(src.join("keys")).unwrap();
    fs::create_dir_all(dst.parent().unwrap()).unwrap();
    symlink(tmp.path(), &dst).unwrap();
    assert!(run(&tmp, 8).is_err());
    assert!(!tmp.path().join("config").exists());
}

#[test]
fn refuses_changes_to_the_source_and_overlapping_mounts() {
    let (tmp, src, _) = fixture();
    fs::write(src.join("a"), b"a").unwrap();
    let metadata = src.join("a").metadata().unwrap();
    fs::rename(src.join("a"), src.join("b")).unwrap();
    fs::write(src.join("a"), b"b").unwrap();
    assert!(copy::unchanged(&File::open(&src).unwrap(), "a", &metadata).is_err());
    for excluded in [
        src.join("app"),
        tmp.path().join("Media"),
        tmp.path().join("USB/LarOS Archive"),
    ] {
        let e = tree::run(
            tmp.path(),
            &tmp.path().join("USB"),
            Path::new("/dev/null"),
            &[excluded],
            &rule(),
        )
        .unwrap_err();
        assert_eq!(e.kind(), std::io::ErrorKind::PermissionDenied);
    }
}

#[test]
fn demands_a_unique_non_system_disk_at_the_configured_mount() {
    let mount = Path::new("/files/Volumes/USB");
    let disk = Disk {
        name: DiskName::parse("sdc").unwrap(),
        model: None,
        serial: None,
        size_bytes: 0,
        transport: Transport::Usb,
        rotational: false,
        removable: true,
        partitions: vec![Partition {
            name: DiskName::parse("sdc1").unwrap(),
            fs_type: Some("ext4".into()),
            label: None,
            uuid: Some("ab-12".into()),
            size_bytes: 0,
            mount_point: Some(mount.into()),
            other_mounts: vec![],
            total_bytes: None,
            used_bytes: None,
        }],
    };
    let disks = std::slice::from_ref(&disk);
    assert_eq!(
        device(disks, &[], mount, "ab-12").unwrap(),
        Path::new("/dev/sdc1")
    );
    assert!(device(&[], &[], mount, "ab-12").is_err());
    assert!(device(disks, &[], mount, "other").is_err());
    assert!(device(disks, &[mount.into()], mount, "ab-12").is_err());
    assert!(device(disks, &[], Path::new("/other"), "ab-12").is_err());
    assert!(device(&[disk.clone(), disk], &[], mount, "ab-12").is_err());
}
