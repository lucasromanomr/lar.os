//! The system journal: the log the LarOS service, the kernel and the rest of the machine write
//! to, read for Settings > Advanced.

use std::fmt;
use std::pin::Pin;
use std::task::{Context, Poll};
use std::time::SystemTime;

use async_trait::async_trait;
use futures_core::Stream;

use crate::DomainError;

/// Which part of the journal to read.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum JournalSource {
    /// The LarOS service itself.
    Lar,
    /// The kernel's messages (what `dmesg` shows).
    Kernel,
    /// Everything on the machine.
    System,
}

impl JournalSource {
    /// Reads the name the API uses: `lar`, `kernel` or `system`.
    pub fn parse(raw: &str) -> Result<Self, DomainError> {
        match raw {
            "lar" => Ok(Self::Lar),
            "kernel" => Ok(Self::Kernel),
            "system" => Ok(Self::System),
            _ => Err(DomainError::Invalid(
                "source must be lar, kernel or system".into(),
            )),
        }
    }
}

/// How urgent an entry is, the syslog levels folded into the five a person tells apart.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum JournalPriority {
    /// Syslog 0 to 3: emergency, alert, critical, error.
    Error,
    /// Syslog 4.
    Warning,
    /// Syslog 5.
    Notice,
    /// Syslog 6.
    Info,
    /// Syslog 7.
    Debug,
}

impl JournalPriority {
    /// The level for a syslog number; anything unknown counts as info.
    pub fn from_syslog(level: u8) -> Self {
        match level {
            0..=3 => Self::Error,
            4 => Self::Warning,
            5 => Self::Notice,
            7 => Self::Debug,
            _ => Self::Info,
        }
    }
}

/// One journal entry.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct JournalEntry {
    pub at: SystemTime,
    pub priority: JournalPriority,
    /// The program that wrote it (`lar`, `kernel`, `sshd`...), empty when the journal has none.
    pub identifier: String,
    /// The text, without a trailing newline.
    pub message: String,
    /// Full tracing target, when the message is a LarOS event.
    pub target: Option<String>,
    /// Ordered key/value pairs from the tracing event.
    pub fields: Vec<LogField>,
}

/// A field written with a tracing event.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LogField {
    /// The tracing field name.
    pub key: String,
    /// The field's rendered value.
    pub value: String,
}

/// How many past entries to send before (optionally) following new ones.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct JournalTail(u32);

impl JournalTail {
    pub const DEFAULT: Self = Self(500);
    pub const MAX: u32 = 5000;

    /// A tail of 1 to [`Self::MAX`] entries.
    pub fn new(entries: u32) -> Result<Self, DomainError> {
        if !(1..=Self::MAX).contains(&entries) {
            return Err(DomainError::Invalid(format!(
                "tail must be between 1 and {}",
                Self::MAX
            )));
        }
        Ok(Self(entries))
    }

    pub fn get(self) -> u32 {
        self.0
    }
}

/// What to read from the journal.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct JournalQuery {
    pub source: JournalSource,
    pub tail: JournalTail,
    /// Keep the stream open and send new entries as they are written.
    pub follow: bool,
}

/// Entries as they arrive; dropping it stops reading.
pub struct JournalEntries(Pin<Box<dyn Stream<Item = Result<JournalEntry, DomainError>> + Send>>);

impl JournalEntries {
    pub fn new(stream: impl Stream<Item = Result<JournalEntry, DomainError>> + Send + 'static) -> Self {
        Self(Box::pin(stream))
    }
}

impl Stream for JournalEntries {
    type Item = Result<JournalEntry, DomainError>;

    fn poll_next(mut self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<Option<Self::Item>> {
        self.0.as_mut().poll_next(cx)
    }
}

impl fmt::Debug for JournalEntries {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("JournalEntries")
    }
}

/// Reads the machine's journal.
#[async_trait]
pub trait Journal: Send + Sync {
    /// The last `query.tail` entries of `query.source`, then new ones while `query.follow`.
    async fn read(&self, query: JournalQuery) -> Result<JournalEntries, DomainError>;
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_sources() {
        assert_eq!(JournalSource::parse("lar").unwrap(), JournalSource::Lar);
        assert_eq!(JournalSource::parse("kernel").unwrap(), JournalSource::Kernel);
        assert_eq!(JournalSource::parse("system").unwrap(), JournalSource::System);
        assert!(JournalSource::parse("../etc").is_err());
    }

    #[test]
    fn folds_syslog_levels() {
        let got: Vec<_> = (0..=8).map(JournalPriority::from_syslog).collect();
        use JournalPriority::*;
        assert_eq!(
            got,
            [Error, Error, Error, Error, Warning, Notice, Info, Debug, Info]
        );
    }

    #[test]
    fn bounds_the_tail() {
        assert!(JournalTail::new(0).is_err());
        assert!(JournalTail::new(5001).is_err());
        assert_eq!(JournalTail::new(5000).unwrap().get(), 5000);
    }
}
