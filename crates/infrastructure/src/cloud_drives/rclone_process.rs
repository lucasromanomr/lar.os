//! The real [`Launcher`]: `rclone mount` in the foreground, its output read
//! line by line, scrubbed of tokens and logged; `fusermount3 -uz` to detach
//! a mount that is left behind.

use std::collections::VecDeque;
use std::ffi::OsString;
use std::path::PathBuf;
use std::process::Stdio;
use std::sync::{Arc, Mutex, PoisonError};
use std::time::Duration;

use async_trait::async_trait;
use lar_domain::cloud_drives::{CloudDriveId, exit_reason, scrub_line};
use tokio::io::{AsyncBufReadExt, BufReader};
use tokio::process::{Child, Command};
use tokio::task::JoinHandle;

use super::supervisor::{Launcher, Process};
use crate::disks::command::run;

/// Lines of output kept to explain an exit.
const KEPT_LINES: usize = 20;
/// `fusermount3` gets this long.
pub(crate) const FUSERMOUNT_LIMIT: Duration = Duration::from_secs(15);

/// Starts `rclone` with prepared arguments for one drive.
#[derive(Debug, Clone)]
pub(crate) struct RcloneLauncher {
    pub id: CloudDriveId,
    /// From [`lar_domain::cloud_drives::mount_args`].
    pub args: Vec<OsString>,
    /// The mount folder, detached by [`Launcher::release`].
    pub dir: PathBuf,
}

/// A running `rclone mount`.
struct RcloneProcess {
    child: Child,
    lines: Arc<Mutex<VecDeque<String>>>,
    reader: Option<JoinHandle<()>>,
}

#[async_trait]
impl Launcher for RcloneLauncher {
    async fn launch(&self) -> Result<Box<dyn Process>, String> {
        let mut child = Command::new("rclone")
            .args(&self.args)
            .env("LC_ALL", "C")
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::piped())
            .kill_on_drop(true)
            .spawn()
            .map_err(|e| format!("could not start rclone: {e}"))?;
        let lines = Arc::new(Mutex::new(VecDeque::with_capacity(KEPT_LINES)));
        let reader = child.stderr.take().map(|stderr| {
            let (id, lines) = (self.id, lines.clone());
            // Ends at EOF, when rclone exits: no cancellation needed.
            tokio::spawn(async move {
                let mut reader = BufReader::new(stderr).lines();
                while let Ok(Some(line)) = reader.next_line().await {
                    let line = scrub_line(&line);
                    tracing::info!(drive = id, "rclone: {line}");
                    let mut kept = lines.lock().unwrap_or_else(PoisonError::into_inner);
                    if kept.len() == KEPT_LINES {
                        kept.pop_front();
                    }
                    kept.push_back(line);
                }
            })
        });
        Ok(Box::new(RcloneProcess { child, lines, reader }))
    }

    async fn release(&self) {
        // Lazy: detached now even if busy; the kernel cleans up once unused.
        let args = ["-u".as_ref(), "-z".as_ref(), self.dir.as_os_str()];
        let _ = run("fusermount3", args, FUSERMOUNT_LIMIT).await;
    }
}

#[async_trait]
impl Process for RcloneProcess {
    async fn wait(&mut self) -> String {
        let status = self.child.wait().await;
        // The output ends with the process; take its last lines.
        if let Some(reader) = self.reader.take() {
            let _ = tokio::time::timeout(Duration::from_secs(2), reader).await;
        }
        let lines: Vec<String> = self
            .lines
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .iter()
            .cloned()
            .collect();
        match status {
            Ok(s) if lines.is_empty() => format!("rclone stopped ({s})"),
            Ok(_) => exit_reason(&lines),
            Err(e) => format!("rclone could not be waited for: {e}"),
        }
    }

    async fn kill(&mut self) {
        let _ = self.child.kill().await;
    }
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]

    use super::*;

    #[tokio::test]
    async fn a_missing_or_failing_rclone_is_a_message() {
        let launcher = RcloneLauncher {
            id: 1,
            args: vec!["--lar-no-such-flag".into()],
            dir: "/nonexistent/lar-test".into(),
        };
        match launcher.launch().await {
            // No rclone here: the message says so.
            Err(e) => assert!(e.contains("could not start rclone")),
            // rclone installed: it refuses the flag and says why.
            Ok(mut p) => assert!(!p.wait().await.is_empty()),
        }
        launcher.release().await;
    }
}
