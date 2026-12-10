/// Everything the handlers can reach: one field per feature, each holding that
/// feature's use cases. Built once by the composition root (`lar-server`).
#[derive(Debug, Clone)]
pub struct AppState {
    pub auth: crate::auth::AuthState,
    pub system: crate::system::SystemState,
    pub files: crate::files::FilesState,
    pub media: crate::media::MediaState,
    pub terminal: crate::terminal::TerminalState,
    pub store: crate::store::StoreState,
    pub apps: crate::apps::AppsState,
    pub app_jobs: crate::apps::AppJobsState,
    pub migration: crate::migration::MigrationState,
    pub network: crate::network::NetworkState,
    pub power: crate::power::PowerState,
    pub disks: crate::disks::DisksState,
    pub remote_mounts: crate::remote_mounts::RemoteMountsState,
    pub cloud_drives: crate::cloud_drives::CloudDrivesState,
    pub settings: crate::settings::SettingsState,
    pub shares: crate::shares::SharesState,
    pub share_links: crate::share_links::ShareLinksState,
    pub volumes: crate::volumes::VolumesState,
    pub docker_space: crate::docker_space::DockerSpaceState,
    pub imports: crate::imports::ImportsState,
    pub gateway: crate::gateway::GatewayState,
    pub certificates: crate::certificates::CertificatesState,
    pub links: crate::links::LinksState,
    pub desktop: crate::desktop::DesktopState,
    pub cloudflare: crate::cloudflare::CloudflareState,
    pub tailscale: crate::tailscale::TailscaleState,
    pub updates: crate::updates::UpdatesState,
    /// `LAR_TRIAL`: refuse machine-wide actions (see `crate::trial`).
    pub trial: bool,
}
