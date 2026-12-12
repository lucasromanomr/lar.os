//! Adapter: per-app settings in the `apps_settings` table.

use std::collections::BTreeMap;

use async_trait::async_trait;
use lar_domain::DomainError;
use lar_domain::apps::{
    AppId, AppNetwork, AppSettings, AppSettingsRepository, GpuMode, ImagePolicy, ImageRef, RestartPolicy,
};
use sqlx::SqlitePool;

use super::settings_overrides_json as overrides_json;

/// App settings in SQLite; an app without a row has the default settings.
#[derive(Debug, Clone)]
pub struct SqliteAppSettings {
    pool: SqlitePool,
}

impl SqliteAppSettings {
    /// Uses the shared database pool.
    pub fn new(pool: SqlitePool) -> Self {
        Self { pool }
    }
}

#[derive(sqlx::FromRow)]
struct Row {
    auto_update: bool,
    restart: Option<String>,
    memory_mib: Option<i64>,
    read_only: String,
    network: String,
    gpu: String,
    image_policy: String,
    image_pins: String,
    display_name: Option<String>,
    icon_url: Option<String>,
    open_in_window: bool,
    overrides: String,
}

impl Row {
    fn into_settings(self) -> Result<AppSettings, DomainError> {
        let bad = |what: &str| DomainError::external("stored app settings", what.to_owned());
        Ok(AppSettings {
            auto_update: self.auto_update,
            restart: self
                .restart
                .as_deref()
                .map(RestartPolicy::parse)
                .transpose()
                .map_err(|_| bad("restart"))?,
            memory_mib: self
                .memory_mib
                .map(u32::try_from)
                .transpose()
                .map_err(|_| bad("memory"))?,
            read_only: serde_json::from_str(&self.read_only).map_err(|_| bad("read-only folders"))?,
            network: match self.network.as_str() {
                "default" => AppNetwork::Default,
                "host" => AppNetwork::Host,
                "shared" => AppNetwork::Shared,
                _ => return Err(bad("network")),
            },
            gpu: match self.gpu.as_str() {
                "none" => GpuMode::None,
                "auto" => GpuMode::Auto,
                _ => return Err(bad("gpu")),
            },
            image_policy: match self.image_policy.as_str() {
                "follow" => ImagePolicy::Follow,
                "pinned" => {
                    let pins: BTreeMap<String, String> =
                        serde_json::from_str(&self.image_pins).map_err(|_| bad("image pins"))?;
                    ImagePolicy::Pinned(pins.into_iter().map(|(k, v)| (k, ImageRef::parse(&v))).collect())
                }
                _ => return Err(bad("image policy")),
            },
            display_name: self.display_name,
            icon_url: self.icon_url,
            open_in_window: self.open_in_window,
            overrides: overrides_json::from_json(&self.overrides)?,
        })
    }
}

/// The policy column and the pins as JSON (`{}` when following tags).
fn policy_columns(p: &ImagePolicy) -> Result<(&'static str, String), DomainError> {
    let (name, pins) = match p {
        ImagePolicy::Follow => ("follow", BTreeMap::new()),
        ImagePolicy::Pinned(pins) => ("pinned", pins.iter().map(|(k, v)| (k, v.to_string())).collect()),
    };
    let json = serde_json::to_string(&pins).map_err(|e| DomainError::external("app settings", e))?;
    Ok((name, json))
}

fn network_name(n: AppNetwork) -> &'static str {
    match n {
        AppNetwork::Default => "default",
        AppNetwork::Host => "host",
        AppNetwork::Shared => "shared",
    }
}

fn db(e: sqlx::Error) -> DomainError {
    DomainError::external("database", e)
}

#[async_trait]
impl AppSettingsRepository for SqliteAppSettings {
    async fn get(&self, id: &AppId) -> Result<AppSettings, DomainError> {
        sqlx::query_as::<_, Row>(
            "SELECT auto_update, restart, memory_mib, read_only, network, gpu, image_policy, image_pins, \
             display_name, icon_url, open_in_window, overrides \
             FROM apps_settings WHERE app_id = ?",
        )
        .bind(id.as_str())
        .fetch_optional(&self.pool)
        .await
        .map_err(db)?
        .map_or(Ok(AppSettings::default()), Row::into_settings)
    }

    async fn save(&self, id: &AppId, s: &AppSettings) -> Result<(), DomainError> {
        let read_only =
            serde_json::to_string(&s.read_only).map_err(|e| DomainError::external("app settings", e))?;
        let (policy, pins) = policy_columns(&s.image_policy)?;
        sqlx::query(
            "INSERT OR REPLACE INTO apps_settings \
             (app_id, auto_update, restart, memory_mib, read_only, network, gpu, image_policy, image_pins, \
             display_name, icon_url, open_in_window, overrides) \
             VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?)",
        )
        .bind(id.as_str())
        .bind(s.auto_update)
        .bind(s.restart.map(RestartPolicy::as_str))
        .bind(s.memory_mib.map(i64::from))
        .bind(read_only)
        .bind(network_name(s.network))
        .bind(match s.gpu {
            GpuMode::None => "none",
            GpuMode::Auto => "auto",
        })
        .bind(policy)
        .bind(pins)
        .bind(&s.display_name)
        .bind(&s.icon_url)
        .bind(s.open_in_window)
        .bind(overrides_json::to_json(&s.overrides)?)
        .execute(&self.pool)
        .await
        .map(drop)
        .map_err(db)
    }

    async fn delete(&self, id: &AppId) -> Result<(), DomainError> {
        sqlx::query("DELETE FROM apps_settings WHERE app_id = ?")
            .bind(id.as_str())
            .execute(&self.pool)
            .await
            .map(drop)
            .map_err(db)
    }
}

#[cfg(test)]
mod tests {
    use lar_domain::apps::{
        AppOverrides, EnvOverride, ImageTagOverride, LabelOverride, PortOverride, PortProtocol,
        VolumeOverride,
    };

    use super::*;
    use crate::db;

    #[tokio::test]
    async fn saves_reads_and_deletes() {
        let repo = SqliteAppSettings::new(db::memory().await.unwrap());
        let id = AppId::parse("web").unwrap();
        assert_eq!(repo.get(&id).await.unwrap(), AppSettings::default());
        let settings = AppSettings {
            auto_update: true,
            restart: Some(RestartPolicy::UnlessStopped),
            memory_mib: Some(512),
            read_only: vec!["/DATA/Media".into()],
            network: AppNetwork::Shared,
            gpu: GpuMode::Auto,
            image_policy: ImagePolicy::Pinned(BTreeMap::from([(
                "web".to_owned(),
                ImageRef::parse("nginx:alpine@sha256:aa"),
            )])),
            display_name: Some("Site".into()),
            icon_url: Some("/icons/site.png".into()),
            open_in_window: true,
            overrides: AppOverrides {
                image_tags: vec![ImageTagOverride {
                    service: "web".into(),
                    tag: "alpine".into(),
                }],
                ports: vec![PortOverride {
                    service: "web".into(),
                    container_port: 53,
                    protocol: PortProtocol::Udp,
                    host_port: 5353,
                }],
                env: vec![EnvOverride {
                    service: "web".into(),
                    name: "TOKEN".into(),
                    value: "s3cret".into(),
                }],
                volumes: vec![VolumeOverride {
                    service: "web".into(),
                    host_path: "/DATA/Media".into(),
                    container_path: "/media".into(),
                    read_only: true,
                }],
                labels: vec![LabelOverride {
                    service: "web".into(),
                    key: "traefik.enable".into(),
                    value: "true".into(),
                }],
            },
        };
        repo.save(&id, &settings).await.unwrap();
        assert_eq!(repo.get(&id).await.unwrap(), settings);
        repo.save(&id, &AppSettings::default()).await.unwrap();
        assert_eq!(repo.get(&id).await.unwrap(), AppSettings::default());
        repo.delete(&id).await.unwrap();
        assert_eq!(repo.get(&id).await.unwrap(), AppSettings::default());
    }
}
