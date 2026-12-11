//! Adapter: a restart is a graceful shutdown that ends with an exit code the
//! service manager restarts on.

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use lar_domain::factory_reset::ServerRestart;
use tokio_util::sync::CancellationToken;

/// Exit code after a requested restart (`EX_TEMPFAIL`). `lar.service` has
/// `Restart=on-failure`, so systemd starts LarOS again a few seconds later.
pub const RESTART_EXIT_CODE: i32 = 75;

/// Cancels the server's shutdown token and remembers that a restart, not a
/// stop, was asked for; the composition root reads [`RestartSignal::requested`]
/// once the server has stopped.
#[derive(Debug, Clone)]
pub struct RestartSignal {
    shutdown: CancellationToken,
    requested: Arc<AtomicBool>,
}

impl RestartSignal {
    pub fn new(shutdown: CancellationToken) -> Self {
        Self {
            shutdown,
            requested: Arc::default(),
        }
    }

    /// Whether [`ServerRestart::restart`] was called.
    pub fn requested(&self) -> bool {
        self.requested.load(Ordering::Acquire)
    }
}

impl ServerRestart for RestartSignal {
    fn restart(&self) {
        self.requested.store(true, Ordering::Release);
        self.shutdown.cancel();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn restart_cancels_the_shutdown_token_and_is_remembered() {
        let token = CancellationToken::new();
        let signal = RestartSignal::new(token.clone());
        assert!(!signal.requested());
        signal.restart();
        assert!(token.is_cancelled());
        assert!(signal.requested());
    }
}
