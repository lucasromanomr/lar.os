use std::path::PathBuf;

use time::OffsetDateTime;

use super::Snapshot;

/// The snapshot paths an in-place restore may write: only those the item
/// uses on this machine now. A repository on a share could be tampered with,
/// and LarOS runs as root, so a path the snapshot names is never trusted alone.
pub fn restorable_paths(snapshot: &Snapshot, current: &[PathBuf]) -> Vec<PathBuf> {
    current
        .iter()
        .filter(|p| {
            snapshot
                .paths
                .iter()
                .any(|s| std::path::Path::new(s) == p.as_path())
        })
        .cloned()
        .collect()
}

/// `<subject> <YYYY-MM-DD HH.MM>`: the folder under `Restored/` a snapshot
/// is restored into (no `:`, which SMB clients refuse).
pub fn restore_folder_name(snapshot: &Snapshot) -> String {
    let t = OffsetDateTime::from(snapshot.time);
    format!(
        "{} {:04}-{:02}-{:02} {:02}.{:02}",
        snapshot.subject,
        t.year(),
        u8::from(t.month()),
        t.day(),
        t.hour(),
        t.minute()
    )
}

#[cfg(test)]
mod tests {
    use std::time::{Duration, SystemTime};

    use super::*;
    use crate::backups::{SnapshotId, Subject};

    fn snap(paths: &[&str]) -> Snapshot {
        Snapshot {
            id: SnapshotId::parse("abcdef12").unwrap(),
            subject: Subject::System,
            time: SystemTime::UNIX_EPOCH + Duration::from_secs(1_765_400_000),
            paths: paths.iter().map(|p| (*p).to_owned()).collect(),
            size_bytes: None,
        }
    }

    #[test]
    fn restores_only_paths_in_use_now() {
        let s = snap(&["/DATA/AppData/a", "/etc"]);
        let current = [PathBuf::from("/DATA/AppData/a"), PathBuf::from("/DATA/AppData/b")];
        assert_eq!(
            restorable_paths(&s, &current),
            vec![PathBuf::from("/DATA/AppData/a")]
        );
    }

    #[test]
    fn names_the_folder_after_subject_and_time() {
        assert_eq!(restore_folder_name(&snap(&[])), "LarOS 2025-12-10 20.53");
    }
}
