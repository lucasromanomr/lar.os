use std::os::unix::fs::PermissionsExt;

use super::*;

const OURS: &str = "/var/lib/lar/samba/lar.conf";
const BEFORE: &str = "[global]\n   workgroup = HOME\n\n[homes]\n   browseable = no\n";
const AFTER: &str = "[global]\n   workgroup = HOME\n   include = /var/lib/lar/samba/lar.conf\n\n[homes]\n   browseable = no\n";

/// `testparm` stand-ins: `true` accepts everything, `false` refuses everything.
fn accepts() -> PathBuf {
    "true".into()
}

fn refuses() -> PathBuf {
    "false".into()
}

fn setup() -> (tempfile::TempDir, PathBuf) {
    let tmp = tempfile::tempdir().unwrap();
    let main = tmp.path().join("smb.conf");
    std::fs::write(&main, BEFORE).unwrap();
    std::fs::set_permissions(&main, std::fs::Permissions::from_mode(0o640)).unwrap();
    (tmp, main)
}

fn names(dir: &Path) -> Vec<String> {
    let mut names: Vec<String> = std::fs::read_dir(dir)
        .unwrap()
        .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
        .collect();
    names.sort();
    names
}

fn backups(dir: &Path) -> Vec<String> {
    names(dir)
        .into_iter()
        .filter(|n| n.starts_with("smb.conf.lar-backup-"))
        .collect()
}

#[tokio::test]
async fn adds_the_line_keeping_mode_and_a_backup() {
    let (tmp, main) = setup();
    assert_eq!(
        add_include(&main, OURS, &accepts()).await.unwrap(),
        IncludeChange::Added
    );
    assert_eq!(std::fs::read_to_string(&main).unwrap(), AFTER);
    let mode = std::fs::metadata(&main).unwrap().permissions().mode() & 0o777;
    assert_eq!(mode, 0o640);
    let saved = backups(tmp.path());
    assert_eq!(saved.len(), 1, "{saved:?}");
    assert_eq!(
        std::fs::read_to_string(tmp.path().join(&saved[0])).unwrap(),
        BEFORE
    );
    assert_eq!(names(tmp.path()).len(), 2, "no temporary left behind");
}

#[tokio::test]
async fn already_included_writes_nothing() {
    let (tmp, main) = setup();
    std::fs::write(&main, AFTER).unwrap();
    assert_eq!(
        add_include(&main, OURS, &refuses()).await.unwrap(),
        IncludeChange::AlreadyPresent
    );
    assert_eq!(names(tmp.path()), ["smb.conf"]);
}

#[tokio::test]
async fn a_refusal_by_testparm_leaves_smb_conf_untouched() {
    let (tmp, main) = setup();
    let err = add_include(&main, OURS, &refuses()).await.unwrap_err();
    assert!(matches!(err, DomainError::Invalid(_)), "{err:?}");
    assert_eq!(std::fs::read_to_string(&main).unwrap(), BEFORE);
    assert_eq!(names(tmp.path()), ["smb.conf"], "no backup, no temporary");
}

#[tokio::test]
async fn without_testparm_nothing_changes() {
    let (tmp, main) = setup();
    let err = add_include(&main, OURS, Path::new("lar-no-testparm"))
        .await
        .unwrap_err();
    assert!(matches!(err, DomainError::Unavailable("testparm")), "{err:?}");
    assert_eq!(std::fs::read_to_string(&main).unwrap(), BEFORE);
    assert_eq!(names(tmp.path()), ["smb.conf"]);
}

#[tokio::test]
async fn a_missing_smb_conf_is_not_found() {
    let tmp = tempfile::tempdir().unwrap();
    let err = add_include(&tmp.path().join("smb.conf"), OURS, &accepts())
        .await
        .unwrap_err();
    assert!(matches!(err, DomainError::NotFound(_)), "{err:?}");
    assert!(names(tmp.path()).is_empty());
}

#[tokio::test]
async fn a_symlinked_smb_conf_changes_the_real_file() {
    let (tmp, real) = setup();
    let link_dir = tmp.path().join("etc");
    std::fs::create_dir(&link_dir).unwrap();
    let link = link_dir.join("smb.conf");
    std::os::unix::fs::symlink(&real, &link).unwrap();
    add_include(&link, OURS, &accepts()).await.unwrap();
    assert!(std::fs::symlink_metadata(&link).unwrap().file_type().is_symlink());
    assert_eq!(std::fs::read_to_string(&real).unwrap(), AFTER);
    assert_eq!(backups(tmp.path()).len(), 1);
}

#[tokio::test]
async fn keeps_only_the_newest_backups() {
    let (tmp, main) = setup();
    for old in [
        "20200101T000000Z",
        "20210101T000000Z",
        "20220101T000000Z",
        "20230101T000000Z",
    ] {
        std::fs::write(tmp.path().join(format!("smb.conf.lar-backup-{old}")), "old").unwrap();
    }
    add_include(&main, OURS, &accepts()).await.unwrap();
    let kept = backups(tmp.path());
    assert_eq!(kept.len(), KEEP_BACKUPS, "{kept:?}");
    assert_eq!(kept[0], "smb.conf.lar-backup-20220101T000000Z");
    assert_eq!(
        std::fs::read_to_string(tmp.path().join(&kept[2])).unwrap(),
        BEFORE
    );
}
