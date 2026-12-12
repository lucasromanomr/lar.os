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
