//! Only a full copy of the supported recipe can be rehearsed.

use super::{Snapshot, SnapshotId, Subject};
use crate::DomainError;

/// A single unambiguous default Memos data directory inside a snapshot.
#[derive(Debug)]
pub struct MemosCopy<'a> {
    snapshot: &'a SnapshotId,
    directory: String,
}

impl<'a> MemosCopy<'a> {
    /// Reject another app, settings-only copies and nonstandard or ambiguous mounts.
    pub fn from_snapshot(snapshot: &'a Snapshot) -> Result<Self, DomainError> {
        let unsupported = || DomainError::invalid("backup_trial_unsupported", "expected a full Memos copy");
        if !matches!(&snapshot.subject, Subject::App(id) if id.as_str() == "laros--memos") {
            return Err(unsupported());
        }
        let mut dirs = snapshot.paths.iter().filter(|path| {
            path.starts_with('/')
                && (path.ends_with("/AppData/laros--memos/data") || moved_root(path))
                && path.len() < 4096
                && !path.contains(['\0', '\r', '\n'])
                && path[1..].split('/').all(|p| !matches!(p, "" | "." | ".."))
        });
        let directory = dirs.next().ok_or_else(unsupported)?;
        if dirs.next().is_some() {
            return Err(unsupported());
        }
        Ok(Self {
            snapshot: &snapshot.id,
            // A relocated backup contains the whole managed tree, one level
            // above the recipe's actual bind mount.
            directory: if moved_root(directory) {
                format!("{directory}/data")
            } else {
                directory.clone()
            },
        })
    }

    /// Exact ID selected from the plan's repository.
    pub fn snapshot(&self) -> &SnapshotId {
        self.snapshot
    }

    /// Source of the SQLite database in the archive, never a host file.
    pub fn database(&self) -> String {
        format!("{}/memos_prod.db", self.directory)
    }
}

fn moved_root(path: &str) -> bool {
    let Some((_, relative)) = path
        .strip_suffix("/data")
        .and_then(|s| s.rsplit_once("/Volumes/"))
    else {
        return false;
    };
    relative
        .split_once('/')
        .and_then(|(_, name)| name.strip_prefix("LarOS-laros--memos-"))
        .is_some_and(|nonce| nonce.len() == 16 && nonce.bytes().all(|c| c.is_ascii_hexdigit()))
}

/// A skipped rehearsal is distinct from evidence that the application could not open the data.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TrialFailure {
    /// No local copy of the trusted image.
    Image,
    /// The daemon cannot enforce the required isolation.
    Isolation,
    /// Not enough memory or the database exceeds the allowed size.
    Capacity,
    /// The database is absent, malformed or could not be read.
    Data,
    /// The application did not become healthy.
    Startup,
    /// The time bound was reached.
    Timeout,
}

impl TrialFailure {
    /// Stable, localizable response. Never expose process logs or file contents.
    pub fn error(self) -> DomainError {
        let code = match self {
            Self::Image => "backup_trial_image",
            Self::Isolation => "backup_trial_isolation",
            Self::Capacity => "backup_trial_capacity",
            Self::Data => "backup_trial_data",
            Self::Startup => "backup_trial_startup",
            Self::Timeout => "backup_trial_timeout",
        };
        DomainError::conflict(code, "the isolated Memos check did not pass")
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::apps::AppId;
    use std::time::SystemTime;

    #[test]
    fn requires_exactly_one_default_data_mount_of_the_full_app() {
        let app = AppId::parse("laros--memos").unwrap();
        let data = "/DATA/AppData/laros--memos/data".to_owned();
        let mut snapshot = Snapshot {
            id: SnapshotId::parse("abcdef12").unwrap(),
            subject: Subject::App(app.clone()),
            time: SystemTime::UNIX_EPOCH,
            paths: vec!["/apps/laros--memos".into(), data.clone()],
            size_bytes: None,
        };
        let copy = MemosCopy::from_snapshot(&snapshot).unwrap();
        assert_eq!(copy.snapshot(), &snapshot.id);
        assert_eq!(copy.database(), format!("{data}/memos_prod.db"));
        let moved = "/DATA/Volumes/USB/LarOS-laros--memos-0123456789abcdef/data";
        snapshot.paths = vec![moved.to_owned()];
        assert_eq!(
            MemosCopy::from_snapshot(&snapshot).unwrap().database(),
            format!("{moved}/data/memos_prod.db")
        );
        snapshot.paths.push(data.clone());
        assert!(MemosCopy::from_snapshot(&snapshot).is_err());
        snapshot.paths = vec![data.clone()];
        for subject in [
            Subject::System,
            Subject::AppSettings(app.clone()),
            Subject::App(AppId::parse("other").unwrap()),
        ] {
            snapshot.subject = subject;
            assert!(MemosCopy::from_snapshot(&snapshot).is_err());
        }
        snapshot.subject = Subject::App(app);
        for paths in [
            vec![],
            vec![data.clone(), format!("/other{data}")],
            vec![format!("..{data}")],
            vec![format!("/..{data}")],
            vec![format!("/bad\n{data}")],
            vec![format!("{data}/other")],
        ] {
            snapshot.paths = paths;
            assert!(MemosCopy::from_snapshot(&snapshot).is_err());
        }
    }
}
