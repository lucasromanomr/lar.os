/// Everything the handlers can reach: one field per feature, each holding that
/// feature's use cases. Built once by the composition root (`lar-server`).
#[derive(Debug, Clone)]
pub struct AppState {
    pub system: crate::system::SystemState,
    pub terminal: crate::terminal::TerminalState,
}
