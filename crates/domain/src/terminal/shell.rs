use async_trait::async_trait;

use super::TerminalSize;
use crate::DomainError;

/// Most keyboard input held for a shell that is not reading it, counted from
/// the moment it is written until it reaches the terminal. Nothing a person
/// types or pastes gets close to it.
pub const MAX_PENDING_INPUT: usize = 1024 * 1024;

/// Port: starts an interactive shell inside a pseudo-terminal.
#[async_trait]
pub trait ShellSpawner: Send + Sync {
    async fn spawn(&self, size: TerminalSize) -> Result<Box<dyn Shell>, DomainError>;
}

/// A running shell. Methods take `&self` so output can be awaited while input
/// is written. Dropping it ends the shell and reaps the process.
#[async_trait]
pub trait Shell: Send + Sync {
    /// Next chunk of terminal output; `None` once the terminal has closed.
    async fn read(&self) -> Option<Vec<u8>>;
    /// Queues bytes for the shell as if typed, without waiting for the shell
    /// to read them, so a program that stops reading never stalls the caller.
    /// Fails with `RateLimited` when the input still waiting to reach the
    /// terminal would pass [`MAX_PENDING_INPUT`], and with `Conflict` once the
    /// shell has gone.
    fn write(&self, bytes: Vec<u8>) -> Result<(), DomainError>;
    fn resize(&self, size: TerminalSize) -> Result<(), DomainError>;
    /// Waits for the shell to exit. The exit code, or `None` if a signal ended it.
    async fn wait(&self) -> Option<i32>;
}
