//! What a job writes while it runs (phases, image pulls, Compose output,
//! rollback steps, the final error): the "Install log" people can watch live.

use std::collections::VecDeque;
use std::time::SystemTime;

use super::{EventStream, JobId};

/// Lines one job keeps; older ones drop off the front.
pub const JOB_LOG_LINES: usize = 2_000;
/// Longest line kept, in bytes; longer ones are cut with `…`.
pub const JOB_LOG_LINE_BYTES: usize = 2 * 1024;
/// Bytes of text one job keeps in all.
// shortcut: 2,000 lines of 2 KiB would be 4 MiB per job, and the board keeps 50 jobs; a byte
// budget per job caps the worst case at 50 × 256 KiB. Real install logs are a few KiB.
pub const JOB_LOG_BYTES: usize = 256 * 1024;

/// How serious a job log line is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum JobLogLevel {
    Info,
    Warn,
    Error,
}

/// One line of a job's log.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct JobLogLine {
    /// Position in the job's log, from 1; a reader that missed lines knows which.
    pub seq: u64,
    pub at: SystemTime,
    pub level: JobLogLevel,
    pub text: String,
}

/// A job's log lines, bounded by [`JOB_LOG_LINES`] and [`JOB_LOG_BYTES`].
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct JobLog {
    lines: VecDeque<JobLogLine>,
    bytes: usize,
    last_seq: u64,
}

impl JobLog {
    /// Appends a line (cut to [`JOB_LOG_LINE_BYTES`], without line breaks) and
    /// returns it as kept. The oldest lines go when a bound is passed.
    pub fn push(&mut self, at: SystemTime, level: JobLogLevel, text: &str) -> JobLogLine {
        self.last_seq += 1;
        let line = JobLogLine {
            seq: self.last_seq,
            at,
            level,
            text: clean(text),
        };
        self.bytes += line.text.len();
        self.lines.push_back(line.clone());
        while self.lines.len() > JOB_LOG_LINES || self.bytes > JOB_LOG_BYTES {
            match self.lines.pop_front() {
                Some(old) => self.bytes -= old.text.len(),
                None => break,
            }
        }
        line
    }

    /// Lines after `seq`, oldest first (`0` for all of them).
    pub fn since(&self, seq: u64) -> Vec<JobLogLine> {
        self.lines.iter().filter(|l| l.seq > seq).cloned().collect()
    }

    /// Every line kept, oldest first.
    pub fn lines(&self) -> Vec<JobLogLine> {
        self.since(0)
    }
}

/// One line: control characters (line breaks, colour codes) become spaces or
/// go, and the text is cut on a character boundary.
fn clean(text: &str) -> String {
    let mut out = String::with_capacity(text.len().min(JOB_LOG_LINE_BYTES));
    for c in strip_ansi(text.trim_end()).chars() {
        let c = if c.is_control() { ' ' } else { c };
        if out.len() + c.len_utf8() > JOB_LOG_LINE_BYTES - '…'.len_utf8() {
            out.push('…');
            break;
        }
        out.push(c);
    }
    out
}

/// Drops ANSI escape sequences (`ESC [ … letter`), which Compose prints for colour.
fn strip_ansi(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut chars = text.chars();
    while let Some(c) = chars.next() {
        if c != '\u{1b}' {
            out.push(c);
            continue;
        }
        if chars.next() == Some('[') {
            for c in chars.by_ref() {
                if c.is_ascii_alphabetic() {
                    break;
                }
            }
        }
    }
    out
}

/// A change to some job's log.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum JobLogEvent {
    /// Job `job` wrote `line`.
    Line { job: JobId, line: JobLogLine },
    /// Job `job` finished: its log is complete.
    Ended { job: JobId },
}

/// Port: the live feed of job log lines, apart from the app events so a chatty
/// job cannot push job and container events out of a slow listener's queue.
pub trait JobLogFeed: Send + Sync {
    /// Sends `event` to every listener; nobody listening is fine.
    fn publish(&self, event: JobLogEvent);
    /// Events from now on. A listener that falls behind skips what it missed.
    fn subscribe(&self) -> EventStream<JobLogEvent>;
}

#[cfg(test)]
mod tests {
    use super::*;

    fn at() -> SystemTime {
        SystemTime::UNIX_EPOCH
    }

    #[test]
    fn keeps_the_last_lines_with_rising_numbers() {
        let mut log = JobLog::default();
        for n in 0..JOB_LOG_LINES + 5 {
            log.push(at(), JobLogLevel::Info, &format!("line {n}"));
        }
        let lines = log.lines();
        assert_eq!(lines.len(), JOB_LOG_LINES);
        assert_eq!(lines[0].seq, 6);
        assert_eq!(lines[0].text, "line 5");
        assert_eq!(log.since(2_004).len(), 1);
    }

    #[test]
    fn long_lines_are_cut_and_the_byte_budget_holds() {
        let mut log = JobLog::default();
        let line = log.push(at(), JobLogLevel::Warn, &"é".repeat(5_000));
        assert!(line.text.len() <= JOB_LOG_LINE_BYTES);
        assert!(line.text.ends_with('…'));
        for _ in 0..500 {
            log.push(at(), JobLogLevel::Info, &"x".repeat(2_000));
        }
        let kept: usize = log.lines().iter().map(|l| l.text.len()).sum();
        assert!(kept <= JOB_LOG_BYTES, "{kept}");
        assert!(log.lines().len() < 500);
    }

    #[test]
    fn colour_codes_and_breaks_go() {
        let mut log = JobLog::default();
        let line = log.push(
            at(),
            JobLogLevel::Info,
            "\u{1b}[32m Container web\u{1b}[0m  Started\r\n",
        );
        assert_eq!(line.text, " Container web  Started");
        assert_eq!(log.push(at(), JobLogLevel::Info, "a\nb").text, "a b");
    }
}
