use std::sync::Arc;

use lar_domain::factory_reset::ServerRestart;

/// Use case: restart the LarOS service (Settings > Advanced > Diagnostics). Apps keep running;
/// only the LarOS process stops and its service manager starts it again.
#[derive(Clone)]
pub struct RestartServer {
    restart: Arc<dyn ServerRestart>,
}

impl std::fmt::Debug for RestartServer {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("RestartServer").finish_non_exhaustive()
    }
}

impl RestartServer {
    pub fn new(restart: Arc<dyn ServerRestart>) -> Self {
        Self { restart }
    }

    /// Starts the graceful shutdown that ends in a restart; returns at once.
    pub fn execute(&self) {
        tracing::info!("LarOS restart requested from Settings");
        self.restart.restart();
    }
}

#[cfg(test)]
mod tests {
    use std::sync::atomic::{AtomicBool, Ordering};

    use super::*;

    #[derive(Default)]
    struct Flag(AtomicBool);

    impl ServerRestart for Flag {
        fn restart(&self) {
            self.0.store(true, Ordering::SeqCst);
        }
    }

    #[test]
    fn asks_the_service_manager_port_to_restart() {
        let flag = Arc::new(Flag::default());
        RestartServer::new(flag.clone()).execute();
        assert!(flag.0.load(Ordering::SeqCst));
    }
}
