use std::path::{Path, PathBuf};

use super::{CloudDrive, ProcessState};

/// How a cloud drive is doing right now.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CloudDriveStatus {
    /// Mounted at this folder and its rclone process is running.
    Mounted(PathBuf),
    /// `rclone` or `fusermount3` is missing; holds the packages to install.
    HelperMissing(Vec<&'static str>),
    /// No account is connected yet (or it was disconnected).
    NotConnected,
    /// The mount process is starting, or restarting after a crash.
    Mounting,
    /// Not mounted; the last attempt failed with this message.
    Failed(String),
    /// Connected and not mounted.
    Connected,
}

/// What is known about one drive, gathered by the caller.
#[derive(Debug, Clone, Copy)]
pub struct StatusInputs<'a> {
    /// Mount points of rclone filesystems in the live mount table.
    pub live: &'a [PathBuf],
    /// Packages that are missing (`rclone`, `fuse3`).
    pub missing: &'a [&'static str],
    /// Whether the drive has an rclone config with a token.
    pub connected: bool,
    pub process: &'a ProcessState,
    pub last_error: Option<&'a str>,
}

impl CloudDriveStatus {
    /// Combines the facts in a fixed order:
    /// 1. a process that is restarting means "mounting", even if its dead
    ///    mount is still in the table;
    /// 2. "mounted" needs both the table entry and a running process: a
    ///    FUSE mount left behind by a process that died (or by a previous run
    ///    of the Lar) is not usable;
    /// 3. then missing tools, no account, a process that is starting, the
    ///    last error, and finally plain "connected".
    pub fn resolve(drive: &CloudDrive, facts: StatusInputs<'_>) -> Self {
        if matches!(facts.process, ProcessState::Restarting { .. }) {
            return Self::Mounting;
        }
        if let Some(at) = drive.mount_point.as_deref().filter(|at| is_live(facts.live, at))
            && *facts.process == ProcessState::Running
        {
            return Self::Mounted(at.to_path_buf());
        }
        if !facts.missing.is_empty() {
            return Self::HelperMissing(facts.missing.to_vec());
        }
        if !facts.connected {
            return Self::NotConnected;
        }
        if *facts.process == ProcessState::Starting {
            return Self::Mounting;
        }
        match facts.last_error {
            Some(e) => Self::Failed(e.to_owned()),
            None => Self::Connected,
        }
    }

    /// Whether the drive is mounted.
    pub fn is_mounted(&self) -> bool {
        matches!(self, Self::Mounted(_))
    }
}

fn is_live(live: &[PathBuf], at: &Path) -> bool {
    live.iter().any(|p| p == at)
}

#[cfg(test)]
mod tests {
    use super::super::{CloudDriveSpec, CloudProvider, OAuthClient};
    use super::*;

    fn drive(at: Option<&str>) -> CloudDrive {
        CloudDrive {
            id: 1,
            spec: CloudDriveSpec::parse(
                "Drive",
                CloudProvider::GoogleDrive,
                Some(OAuthClient::parse("id", "secret").unwrap()),
                false,
                true,
            )
            .unwrap(),
            mount_point: at.map(PathBuf::from),
        }
    }

    fn facts<'a>(live: &'a [PathBuf], process: &'a ProcessState) -> StatusInputs<'a> {
        StatusInputs {
            live,
            missing: &[],
            connected: true,
            process,
            last_error: None,
        }
    }

    #[test]
    fn mounted_needs_the_table_and_a_running_process() {
        let live = [PathBuf::from("/DATA/Volumes/Drive")];
        let d = drive(Some("/DATA/Volumes/Drive"));
        assert_eq!(
            CloudDriveStatus::resolve(&d, facts(&live, &ProcessState::Running)),
            CloudDriveStatus::Mounted("/DATA/Volumes/Drive".into())
        );
        // Left behind by a dead process.
        assert_eq!(
            CloudDriveStatus::resolve(&d, facts(&live, &ProcessState::Stopped)),
            CloudDriveStatus::Connected
        );
        let restarting = ProcessState::Restarting {
            attempt: 1,
            last_error: "x".into(),
        };
        assert_eq!(
            CloudDriveStatus::resolve(&d, facts(&live, &restarting)),
            CloudDriveStatus::Mounting
        );
    }

    #[test]
    fn order_of_the_other_states() {
        let d = drive(None);
        let stopped = ProcessState::Stopped;
        let mut f = facts(&[], &stopped);
        f.missing = &["fuse3"];
        f.connected = false;
        assert_eq!(
            CloudDriveStatus::resolve(&d, f),
            CloudDriveStatus::HelperMissing(vec!["fuse3"])
        );
        f.missing = &[];
        assert_eq!(CloudDriveStatus::resolve(&d, f), CloudDriveStatus::NotConnected);
        f.connected = true;
        f.last_error = Some("invalid_grant");
        assert_eq!(
            CloudDriveStatus::resolve(&d, f),
            CloudDriveStatus::Failed("invalid_grant".into())
        );
        let starting = ProcessState::Starting;
        f.process = &starting;
        assert_eq!(CloudDriveStatus::resolve(&d, f), CloudDriveStatus::Mounting);
    }
}
