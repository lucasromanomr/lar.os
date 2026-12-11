//! Reads the system journal by running `journalctl`.

use std::path::PathBuf;
use std::process::Stdio;

use async_trait::async_trait;
use futures_util::stream;
use lar_domain::DomainError;
use lar_domain::system::{Journal, JournalEntries, JournalQuery, JournalSource};
use tokio::io::{AsyncBufReadExt, BufReader};
use tokio::process::{Child, Command};

use super::journal_json::parse_entry;

/// [`Journal`] backed by `journalctl --output=json`.
#[derive(Debug, Clone)]
pub struct JournalctlJournal {
    program: PathBuf,
    /// The systemd unit LarOS runs as.
    unit: String,
}

impl JournalctlJournal {
    /// `journalctl` from the PATH, reading the `lar.service` unit for [`JournalSource::Lar`].
    pub fn system() -> Self {
        Self::new("journalctl", "lar.service")
    }

    pub fn new(program: impl Into<PathBuf>, unit: impl Into<String>) -> Self {
        Self {
            program: program.into(),
            unit: unit.into(),
        }
    }

    fn args(&self, query: JournalQuery) -> Vec<String> {
        let mut args = vec![
            "--output=json".to_owned(),
            "--output-fields=MESSAGE,PRIORITY,SYSLOG_IDENTIFIER,_COMM".to_owned(),
            "--no-pager".to_owned(),
            "--quiet".to_owned(),
            format!("--lines={}", query.tail.get()),
        ];
        match query.source {
            JournalSource::Lar => args.push(format!("--unit={}", self.unit)),
            JournalSource::Kernel => args.push("--dmesg".to_owned()),
            JournalSource::System => {}
        }
        if query.follow {
            args.push("--follow".to_owned());
        }
        args
    }
}

#[async_trait]
impl Journal for JournalctlJournal {
    async fn read(&self, query: JournalQuery) -> Result<JournalEntries, DomainError> {
        let mut child = Command::new(&self.program)
            .args(self.args(query))
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .kill_on_drop(true)
            .spawn()
            .map_err(|e| match e.kind() {
                std::io::ErrorKind::NotFound => DomainError::Unavailable("journal"),
                _ => DomainError::external("journalctl", e),
            })?;
        let stdout = child
            .stdout
            .take()
            .ok_or_else(|| DomainError::external("journalctl", "no output pipe"))?;
        // The child rides along in the stream's state, so dropping the stream kills it.
        // shortcut: a journalctl that exits with an error (no journal, no permission) reads as
        // an empty log; its stderr is dropped.
        let lines = BufReader::new(stdout).lines();
        let entries = stream::unfold((lines, child), |(mut lines, child): (_, Child)| async move {
            loop {
                match lines.next_line().await {
                    Ok(Some(line)) => {
                        if let Some(entry) = parse_entry(&line) {
                            return Some((Ok(entry), (lines, child)));
                        }
                    }
                    Ok(None) => return None,
                    Err(e) => return Some((Err(DomainError::external("journalctl", e)), (lines, child))),
                }
            }
        });
        Ok(JournalEntries::new(entries))
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use std::os::unix::fs::PermissionsExt;

    use futures_util::StreamExt;
    use lar_domain::system::JournalTail;

    use super::*;

    fn query(source: JournalSource, follow: bool) -> JournalQuery {
        JournalQuery {
            source,
            tail: JournalTail::new(20).unwrap(),
            follow,
        }
    }

    #[test]
    fn builds_separate_arguments_per_source() {
        let j = JournalctlJournal::new("journalctl", "lar.service");
        let lar = j.args(query(JournalSource::Lar, true));
        assert!(lar.contains(&"--unit=lar.service".to_owned()));
        assert!(lar.contains(&"--lines=20".to_owned()));
        assert_eq!(lar.last().unwrap(), "--follow");
        assert!(
            j.args(query(JournalSource::Kernel, false))
                .contains(&"--dmesg".to_owned())
        );
        let all = j.args(query(JournalSource::System, false));
        assert!(
            !all.iter()
                .any(|a| a.starts_with("--unit") || a == "--dmesg" || a == "--follow")
        );
    }

    #[tokio::test]
    async fn streams_the_entries_a_fake_journalctl_prints() {
        let dir = tempfile::tempdir().unwrap();
        let fake = dir.path().join("journalctl");
        std::fs::write(
            &fake,
            "#!/bin/sh\necho '{\"__REALTIME_TIMESTAMP\":\"1\",\"PRIORITY\":\"3\",\"SYSLOG_IDENTIFIER\":\"lar\",\"MESSAGE\":\"boom\"}'\necho garbage\n",
        )
        .unwrap();
        std::fs::set_permissions(&fake, std::fs::Permissions::from_mode(0o755)).unwrap();
        let entries: Vec<_> = JournalctlJournal::new(&fake, "lar.service")
            .read(query(JournalSource::Lar, false))
            .await
            .unwrap()
            .collect()
            .await;
        assert_eq!(entries.len(), 1);
        assert_eq!(entries[0].as_ref().unwrap().message, "boom");
    }

    #[tokio::test]
    async fn missing_journalctl_is_unavailable() {
        let err = JournalctlJournal::new("/nonexistent/journalctl", "lar.service")
            .read(query(JournalSource::System, false))
            .await
            .unwrap_err();
        assert!(matches!(err, DomainError::Unavailable(_)));
    }
}
