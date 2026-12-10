use lar_application::system::GetSystemSummary;

/// Use cases the handlers can call, built once by the composition root.
#[derive(Debug, Clone)]
pub struct AppState {
    pub get_system_summary: GetSystemSummary,
}
