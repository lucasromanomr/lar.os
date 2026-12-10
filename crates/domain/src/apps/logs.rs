use std::fmt;
use std::pin::Pin;
use std::task::{Context, Poll};

use futures_core::Stream;

use crate::DomainError;

/// How many past lines to send before (optionally) following new ones.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LogTail(u32);

impl LogTail {
    pub const DEFAULT: Self = Self(200);
    pub const MAX: u32 = 5000;

    pub fn new(lines: u32) -> Result<Self, DomainError> {
        if !(1..=Self::MAX).contains(&lines) {
            return Err(DomainError::Invalid(format!(
                "tail must be between 1 and {}",
                Self::MAX
            )));
        }
        Ok(Self(lines))
    }

    /// Default length of a downloaded log.
    pub const DOWNLOAD_DEFAULT: Self = Self(10_000);
    /// Longest downloaded log.
    pub const DOWNLOAD_MAX: u32 = 100_000;

    /// A tail for a download, which may be longer than one shown on screen.
    pub fn for_download(lines: u32) -> Result<Self, DomainError> {
        if !(1..=Self::DOWNLOAD_MAX).contains(&lines) {
            return Err(DomainError::Invalid(format!(
                "tail must be between 1 and {}",
                Self::DOWNLOAD_MAX
            )));
        }
        Ok(Self(lines))
    }

    pub fn get(self) -> u32 {
        self.0
    }
}

/// What part of an app's log to read.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LogQuery {
    pub tail: LogTail,
    /// Keep the stream open and send new lines as they are written.
    pub follow: bool,
}

/// Which output a log line came from.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LogSource {
    Stdout,
    Stderr,
}

/// One line of container output.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LogLine {
    /// Compose service (or container name) that wrote it.
    pub service: String,
    pub source: LogSource,
    /// The text, without the trailing newline.
    pub text: String,
}

/// Log lines as they arrive. Ends when the containers stop writing (or right
/// after the tail when not following); dropping it stops reading.
pub struct LogLines(Pin<Box<dyn Stream<Item = Result<LogLine, DomainError>> + Send>>);

impl LogLines {
    pub fn new(stream: impl Stream<Item = Result<LogLine, DomainError>> + Send + 'static) -> Self {
        Self(Box::pin(stream))
    }
}

impl Stream for LogLines {
    type Item = Result<LogLine, DomainError>;

    fn poll_next(mut self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<Option<Self::Item>> {
        self.0.as_mut().poll_next(cx)
    }
}

impl fmt::Debug for LogLines {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("LogLines")
    }
}
