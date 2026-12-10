use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};

use lar_domain::DomainError;
use lar_domain::terminal::{Shell, ShellSpawner, TerminalSize};

/// Most terminals open at once across the whole server.
pub const MAX_SESSIONS: usize = 8;

/// Use case: open a shell for the web terminal, if a slot is free.
#[derive(Clone)]
pub struct OpenTerminal {
    spawner: Arc<dyn ShellSpawner>,
    open: Arc<AtomicUsize>,
}

impl std::fmt::Debug for OpenTerminal {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("OpenTerminal")
            .field("open", &self.open.load(Ordering::Relaxed))
            .finish_non_exhaustive()
    }
}

impl OpenTerminal {
    pub fn new(spawner: Arc<dyn ShellSpawner>) -> Self {
        Self {
            spawner,
            open: Arc::new(AtomicUsize::new(0)),
        }
    }

    pub async fn execute(&self, size: TerminalSize) -> Result<TerminalSession, DomainError> {
        let slot = Slot::take(&self.open)?;
        let shell = self.spawner.spawn(size).await?;
        Ok(TerminalSession { shell, _slot: slot })
    }
}

/// An open terminal. Dropping it ends the shell and frees its slot.
pub struct TerminalSession {
    pub shell: Box<dyn Shell>,
    _slot: Slot,
}

impl std::fmt::Debug for TerminalSession {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("TerminalSession").finish_non_exhaustive()
    }
}

/// One of the `MAX_SESSIONS` places; given back on drop.
#[derive(Debug)]
struct Slot(Arc<AtomicUsize>);

impl Slot {
    fn take(open: &Arc<AtomicUsize>) -> Result<Self, DomainError> {
        open.fetch_update(Ordering::AcqRel, Ordering::Acquire, |n| {
            (n < MAX_SESSIONS).then_some(n + 1)
        })
        .map_err(|_| {
            DomainError::Conflict(format!("at most {MAX_SESSIONS} terminals can be open at once"))
        })?;
        Ok(Self(Arc::clone(open)))
    }
}

impl Drop for Slot {
    fn drop(&mut self) {
        self.0.fetch_sub(1, Ordering::AcqRel);
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Mutex;

    use async_trait::async_trait;

    use super::*;

    #[derive(Default)]
    struct FakeSpawner {
        sizes: Mutex<Vec<TerminalSize>>,
        fail: bool,
    }

    struct FakeShell;

    #[async_trait]
    impl Shell for FakeShell {
        async fn read(&self) -> Option<Vec<u8>> {
            None
        }
        async fn write(&self, _: Vec<u8>) -> Result<(), DomainError> {
            Ok(())
        }
        fn resize(&self, _: TerminalSize) -> Result<(), DomainError> {
            Ok(())
        }
        async fn wait(&self) -> Option<i32> {
            Some(0)
        }
    }

    #[async_trait]
    impl ShellSpawner for FakeSpawner {
        async fn spawn(&self, size: TerminalSize) -> Result<Box<dyn Shell>, DomainError> {
            if self.fail {
                return Err(DomainError::external("pty", "no ptys left"));
            }
            self.sizes.lock().unwrap().push(size);
            Ok(Box::new(FakeShell))
        }
    }

    #[tokio::test]
    async fn spawns_with_the_requested_size() {
        let spawner = Arc::new(FakeSpawner::default());
        let size = TerminalSize::new(120, 40).unwrap();
        let session = OpenTerminal::new(spawner.clone()).execute(size).await.unwrap();
        assert_eq!(session.shell.wait().await, Some(0));
        assert_eq!(*spawner.sizes.lock().unwrap(), vec![size]);
    }

    #[tokio::test]
    async fn refuses_past_the_limit_and_frees_slots_on_drop() {
        let open = OpenTerminal::new(Arc::new(FakeSpawner::default()));
        let mut sessions = Vec::new();
        for _ in 0..MAX_SESSIONS {
            sessions.push(open.execute(TerminalSize::default()).await.unwrap());
        }
        let extra = open.execute(TerminalSize::default()).await;
        assert!(matches!(extra, Err(DomainError::Conflict(_))));

        sessions.pop();
        assert!(open.execute(TerminalSize::default()).await.is_ok());
    }

    #[tokio::test]
    async fn failed_spawn_gives_the_slot_back() {
        let failing = Arc::new(FakeSpawner {
            fail: true,
            ..Default::default()
        });
        let open = OpenTerminal::new(failing);
        for _ in 0..=MAX_SESSIONS {
            assert!(matches!(
                open.execute(TerminalSize::default()).await,
                Err(DomainError::External { .. })
            ));
        }
        assert_eq!(open.open.load(Ordering::Relaxed), 0);
    }
}
