/// Everything the handlers can reach: one field per feature, each holding that
/// feature's use cases. Built once by the composition root (`lar-server`).
#[derive(Debug, Clone)]
pub struct AppState {
    pub auth: crate::auth::AuthState,
    pub system: crate::system::SystemState,
    pub files: crate::files::FilesState,
    pub terminal: crate::terminal::TerminalState,
    pub store: crate::store::StoreState,
    pub apps: crate::apps::AppsState,
    pub app_jobs: crate::apps::AppJobsState,
    pub network: crate::network::NetworkState,
    pub disks: crate::disks::DisksState,
    pub settings: crate::settings::SettingsState,
    pub gateway: crate::gateway::GatewayState,
}
