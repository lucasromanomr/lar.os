use async_trait::async_trait;

use super::RunningImage;
use crate::DomainError;

/// Put in a parked container's name, between its old name and its old restart
/// policy (`jellyfin.homeio-parked.unless-stopped`), so restoring needs no
/// state of its own and other features can tell a parked container apart.
pub const PARKED_MARKER: &str = ".homeio-parked.";

/// Whether a container name is one `LegacyStacks::park` gave.
pub fn is_parked(name: &str) -> bool {
    name.contains(PARKED_MARKER)
}

/// Port: the old system's Docker Compose projects, set aside while LarOS takes an
/// app over and put back if that fails.
#[async_trait]
pub trait LegacyStacks: Send + Sync {
    /// Stops the project's containers and renames them aside, so the new project
    /// can use their names and ports. Nothing is deleted. Returns how many were parked.
    /// A failure can leave the project partly parked; `restore` undoes that too.
    async fn park(&self, project: &str) -> Result<usize, DomainError>;
    /// Undoes `park`, also a partial one: original names and restart policies back,
    /// and the containers start again. Safe to retry after a failure.
    async fn restore(&self, project: &str) -> Result<(), DomainError>;
    /// The exact image each of the project's containers runs, read without
    /// changing anything (parked containers included).
    async fn images(&self, project: &str) -> Result<Vec<RunningImage>, DomainError>;
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn knows_parked_names() {
        assert!(is_parked("jellyfin.homeio-parked.unless-stopped"));
        assert!(!is_parked("jellyfin"));
    }
}
