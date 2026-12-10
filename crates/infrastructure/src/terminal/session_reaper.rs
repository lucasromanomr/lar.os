//! Ends every process a terminal left behind once its session is over.
//!
//! Background jobs (`sleep 600 &`), programs that ignore `SIGHUP` and even
//! programs that moved to a session of their own while keeping the terminal
//! as output all keep the PTY open, and with it the thread reading it. The
//! reaper finds them in `/proc`, sends `SIGHUP`, waits a short grace period
//! and sends `SIGKILL` to whatever is left, so the terminal always closes.

use std::io::Read;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use rustix::process::{Pid, Signal, kill_process};

/// How long processes get to exit on `SIGHUP` before they are killed.
const GRACE: Duration = Duration::from_secs(1);
/// How often the reaper looks again while it waits.
const POLL: Duration = Duration::from_millis(50);

/// What a terminal's processes have in common: the session its shell leads
/// and the terminal device they hold open.
pub(super) struct SessionReaper {
    /// The shell's pid, which is also its session id (portable-pty runs it
    /// under `setsid`).
    session: i32,
    /// The terminal's device, such as `/dev/pts/3`.
    tty: Option<PathBuf>,
    /// A copy of the PTY's master side, held so the device number cannot be
    /// handed to another terminal while the reaper still matches on it.
    _master: Box<dyn Read + Send>,
}

impl SessionReaper {
    /// A reaper for the session `leader` leads on the terminal `tty`.
    pub(super) fn new(leader: i32, tty: Option<PathBuf>, master: Box<dyn Read + Send>) -> Self {
        Self {
            session: leader,
            tty,
            _master: master,
        }
    }

    /// Hangs up every process of the terminal, then kills the ones still
    /// there after the grace period. Blocks for at most about `GRACE`.
    pub(super) fn run(self) {
        if self.signal_all(Signal::HUP) == 0 {
            return;
        }
        let deadline = Instant::now() + GRACE;
        while Instant::now() < deadline {
            std::thread::sleep(POLL);
            if self.targets().is_empty() {
                return;
            }
        }
        self.signal_all(Signal::KILL);
    }

    fn signal_all(&self, signal: Signal) -> usize {
        let targets = self.targets();
        for pid in &targets {
            // A process that exited since the scan is fine to miss.
            let _ = kill_process(*pid, signal);
        }
        targets.len()
    }

    /// Live processes in the session or holding the terminal. Matching on a
    /// fresh `/proc` read, never on a remembered pid, keeps a reused pid safe:
    /// Linux does not hand out a pid still in use as a session id.
    fn targets(&self) -> Vec<Pid> {
        let own = i32::try_from(std::process::id()).unwrap_or(0);
        let Ok(entries) = std::fs::read_dir("/proc") else {
            return Vec::new();
        };
        entries
            .flatten()
            .filter_map(|e| e.file_name().to_str()?.parse::<i32>().ok())
            .filter(|&pid| pid != own && self.belongs(pid))
            .filter_map(Pid::from_raw)
            .collect()
    }

    fn belongs(&self, pid: i32) -> bool {
        let dir = Path::new("/proc").join(pid.to_string());
        let Some(stat) = std::fs::read_to_string(dir.join("stat"))
            .ok()
            .and_then(|s| parse_stat(&s))
        else {
            return false;
        };
        // A zombie holds nothing and cannot be signalled away; its parent reaps it.
        if stat.state == 'Z' {
            return false;
        }
        stat.session == self.session || self.tty.as_deref().is_some_and(|tty| holds(&dir.join("fd"), tty))
    }
}

/// Whether any descriptor in the `/proc/<pid>/fd` directory `fds` points at `tty`.
fn holds(fds: &Path, tty: &Path) -> bool {
    std::fs::read_dir(fds).is_ok_and(|entries| {
        entries
            .flatten()
            .any(|fd| std::fs::read_link(fd.path()).is_ok_and(|target| target == tty))
    })
}

/// The fields of `/proc/<pid>/stat` the reaper needs.
#[derive(Debug, PartialEq, Eq)]
struct Stat {
    state: char,
    session: i32,
}

/// Reads state and session from `/proc/<pid>/stat`. The command name sits in
/// parentheses and may hold spaces or `)`, so fields are counted after the
/// last `)`: state, ppid, pgrp, session.
fn parse_stat(stat: &str) -> Option<Stat> {
    let mut fields = stat.get(stat.rfind(')')? + 1..)?.split_whitespace();
    let state = fields.next()?.chars().next()?;
    let session = fields.nth(2)?.parse().ok()?;
    Some(Stat { state, session })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_state_and_session() {
        let stat = "4242 (sleep) S 1 4200 4100 34816 4242 4194304 0 0";
        assert_eq!(
            parse_stat(stat),
            Some(Stat {
                state: 'S',
                session: 4100
            })
        );
    }

    #[test]
    fn a_command_name_with_spaces_and_parens_does_not_shift_fields() {
        let stat = "7 (a) b (c) Z 1 7 9 0";
        assert_eq!(
            parse_stat(stat),
            Some(Stat {
                state: 'Z',
                session: 9
            })
        );
    }

    #[test]
    fn rejects_truncated_lines() {
        assert_eq!(parse_stat("7 (sh) S 1"), None);
        assert_eq!(parse_stat("no parens"), None);
    }
}
