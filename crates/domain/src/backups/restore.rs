use std::path::PathBuf;

use time::OffsetDateTime;

use super::Snapshot;
use crate::files::FileName;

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

/// Gives each snapshot its own folder under `Restored/`, with a date readable
/// in SMB clients and the full snapshot ID to distinguish copies of one item.
pub fn restore_folder_name(snapshot: &Snapshot) -> String {
    let t = OffsetDateTime::from(snapshot.time);
    let suffix = format!(
        " {:04}-{:02}-{:02} {:02}.{:02}-{}",
        t.year(),
        u8::from(t.month()),
        t.day(),
        t.hour(),
        t.minute(),
        snapshot.id
    );
    let mut subject = snapshot.subject.to_string();
    subject.truncate(subject.floor_char_boundary(FileName::MAX_BYTES - suffix.len()));
    subject.push_str(&suffix);
    subject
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
    fn distinguishes_snapshots_with_the_same_subject_minute_and_prefix() {
        let mut copy = snap(&[]);
        let first = restore_folder_name(&copy);
        assert_eq!(first, "LarOS 2025-12-10 20.53-abcdef12");
        copy.id = SnapshotId::parse("abcdef1234").unwrap();
        assert_eq!(restore_folder_name(&copy), "LarOS 2025-12-10 20.53-abcdef1234");
    }

    #[test]
    fn leaves_space_for_the_id_after_a_long_multibyte_subject() {
        let mut copy = snap(&[]);
        copy.subject = Subject::Folder(crate::files::RelativePath::parse(&"á".repeat(127)).unwrap());
        copy.id = SnapshotId::parse(&"a".repeat(64)).unwrap();
        let name = restore_folder_name(&copy);
        assert!(name.ends_with(copy.id.as_str()));
        assert!(FileName::parse(&name).is_ok());
    }
}
