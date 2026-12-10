use async_trait::async_trait;

use super::TerminalSize;
use crate::DomainError;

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
    /// Sends bytes to the shell as if typed.
    async fn write(&self, bytes: Vec<u8>) -> Result<(), DomainError>;
    fn resize(&self, size: TerminalSize) -> Result<(), DomainError>;
    /// Waits for the shell to exit. The exit code, or `None` if a signal ended it.
    async fn wait(&self) -> Option<i32>;
}
