//! Only exact regular files from eligible snapshots can be recovered.

use super::*;
use lar_domain::backups::Subject;
use std::time::SystemTime;

#[test]
fn file_versions_match_the_exact_regular_entry_and_keep_zero_bytes() {
    let snapshots = ["aaaa0000", "bbbb0000", "cccc0000"].map(|id| Snapshot {
        id: SnapshotId::parse(id).unwrap(),
        subject: Subject::Files,
        paths: vec!["/files".into()],
        time: SystemTime::UNIX_EPOCH,
        size_bytes: None,
    });
    let output = br#"[
        {"snapshot":"aaaa0000","matches":[{"path":"/files/x","type":"file"}]},
        {"snapshot":"bbbb0000","matches":[{"path":"/files/x","type":"symlink"}]},
        {"snapshot":"cccc0000","matches":[{"path":"/files/x/another","type":"file","size":17}]},
        {"snapshot":"eeee0000","matches":[{"path":"/files/x","type":"file","size":20}]}
    ]"#;
    let versions = parse(output, Path::new("/files/x"), &snapshots).unwrap();
    assert_eq!(versions.len(), 1);
    assert_eq!(versions[0].snapshot.as_str(), "aaaa0000");
    assert_eq!(versions[0].size_bytes, 0);
    assert!(parse(b"broken", Path::new("/files/x"), &snapshots).is_err());
}

#[tokio::test(start_paused = true)]
async fn file_versions_stop_a_dump_that_stalls_after_a_partial_write() {
    let dest = tempfile::tempfile().unwrap();
    dest.set_len(1).unwrap();
    let file = tokio::fs::File::from_std(dest);
    let start = tokio::time::Instant::now();
    // The first window sees a partial write. The second must catch the stall.
    let result = timeout(DUMP_WINDOW * 3, wait_for_dump(std::future::pending(), &file, 2))
        .await
        .unwrap();
    assert!(result.is_err());
    assert!(start.elapsed() >= DUMP_WINDOW * 2);
}

#[tokio::test(start_paused = true)]
async fn file_versions_allow_slow_progress_and_require_success_and_exact_size() {
    use std::os::unix::process::ExitStatusExt;

    let dest = tempfile::tempfile().unwrap();
    let file = tokio::fs::File::from_std(dest.try_clone().unwrap());
    let slow = async {
        for len in 1..=4 {
            tokio::time::sleep(DUMP_WINDOW * 3 / 4).await;
            dest.set_len(len)?;
        }
        Ok(ExitStatus::from_raw(0))
    };
    wait_for_dump(slow, &file, 4).await.unwrap();
    for (status, expected) in [(0, 5), (0, 3), (1 << 8, 4)] {
        let exit = std::future::ready(Ok(ExitStatus::from_raw(status)));
        assert!(wait_for_dump(exit, &file, expected).await.is_err());
    }
}
