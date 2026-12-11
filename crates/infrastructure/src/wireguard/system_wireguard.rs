//! The machine's WireGuard: `wg`, `wg-quick@larwg0` under systemd, `apt-get`
//! for the tools and the kernel's routing table.

use std::io::Write;
use std::path::{Path, PathBuf};
use std::time::Duration;

use async_trait::async_trait;
use lar_domain::DomainError;
use lar_domain::wireguard::{
    ForeignTunnel, HostRoute, INTERFACE, ServerConfig, WireguardHost, WireguardLink,
};

use super::command::{output, run};
use super::dump::parse_dump;
use super::routes::parse_routes;

/// `wg` answers at once; `systemctl` may wait for `wg-quick`'s commands.
const WG_LIMIT: Duration = Duration::from_secs(15);
const SYSTEMCTL_LIMIT: Duration = Duration::from_secs(60);
/// A package install on a Raspberry Pi with a slow card and mirror.
const APT_LIMIT: Duration = Duration::from_secs(600);

/// WireGuard on this machine. Paths can be swapped for tests.
#[derive(Debug, Clone)]
pub struct SystemWireguard {
    /// Where `larwg0.conf` and its `syncconf` copy live (`/etc/wireguard`).
    dir: PathBuf,
    wg: PathBuf,
    /// Places `wg-quick` may be installed.
    wg_quick: Vec<PathBuf>,
    systemctl: PathBuf,
    apt: PathBuf,
    route_table: PathBuf,
}

impl Default for SystemWireguard {
    fn default() -> Self {
        Self {
            dir: "/etc/wireguard".into(),
            wg: "wg".into(),
            wg_quick: ["/usr/bin/wg-quick", "/bin/wg-quick", "/usr/local/bin/wg-quick"]
                .into_iter()
                .map(PathBuf::from)
                .collect(),
            systemctl: "systemctl".into(),
            apt: "apt-get".into(),
            route_table: "/proc/net/route".into(),
        }
    }
}

fn unit() -> String {
    format!("wg-quick@{INTERFACE}")
}

impl SystemWireguard {
    /// Uses these files and programs instead of the system ones (tests).
    pub fn with_paths(dir: PathBuf, wg: PathBuf, systemctl: PathBuf, route_table: PathBuf) -> Self {
        Self {
            dir,
            wg,
            systemctl,
            route_table,
            ..Self::default()
        }
    }

    fn quick_path(&self) -> PathBuf {
        self.dir.join(format!("{INTERFACE}.conf"))
    }

    fn sync_path(&self) -> PathBuf {
        self.dir.join(format!("{INTERFACE}.sync"))
    }

    async fn systemctl(&self, args: &[&str]) -> Result<String, DomainError> {
        run("systemctl", &self.systemctl, args, SYSTEMCTL_LIMIT).await
    }

    async fn restart(&self) -> Result<(), DomainError> {
        self.systemctl(&["enable", &unit()]).await?;
        self.systemctl(&["restart", &unit()]).await.map(drop)
    }
}

/// Writes `text` next to `path` with mode 0600 and renames it into place,
/// so no reader ever sees half a file or a moment of wider permissions.
async fn write_secret(path: PathBuf, text: String) -> Result<(), DomainError> {
    tokio::task::spawn_blocking(move || {
        let dir = path.parent().unwrap_or(Path::new("/"));
        std::fs::create_dir_all(dir)?;
        let mut tmp = tempfile::Builder::new().prefix(".lar-").tempfile_in(dir)?;
        tmp.write_all(text.as_bytes())?;
        tmp.as_file().sync_all()?;
        tmp.persist(&path).map_err(|e| e.error)?;
        Ok::<_, std::io::Error>(())
    })
    .await
    .map_err(|e| DomainError::external("wireguard config", e))?
    .map_err(|e| DomainError::external("wireguard config", e))
}

#[async_trait]
impl WireguardHost for SystemWireguard {
    async fn tools_installed(&self) -> bool {
        let wg = output("wg", &self.wg, ["--version"], WG_LIMIT).await;
        let mut quick = false;
        for path in &self.wg_quick {
            quick |= tokio::fs::try_exists(path).await.unwrap_or(false);
        }
        matches!(wg, Ok(ran) if ran.ok) && quick
    }

    async fn install_tools(&self) -> Result<(), DomainError> {
        let install = ["install", "-y", "--no-install-recommends", "wireguard-tools"];
        if output("apt-get", &self.apt, install, APT_LIMIT).await?.ok {
            return Ok(());
        }
        // Package lists may be stale or missing: refresh once and try again.
        run("apt-get", &self.apt, ["update"], APT_LIMIT).await?;
        run("apt-get", &self.apt, install, APT_LIMIT).await.map(drop)
    }

    async fn link(&self) -> Result<WireguardLink, DomainError> {
        match output("wg", &self.wg, ["show", INTERFACE, "dump"], WG_LIMIT).await {
            Ok(ran) if ran.ok => Ok(parse_dump(&ran.stdout)),
            Ok(_) | Err(DomainError::Unavailable(_)) => Ok(WireguardLink::default()),
            Err(e) => Err(e),
        }
    }

    async fn apply(&self, config: &ServerConfig, restart: bool) -> Result<(), DomainError> {
        write_secret(self.quick_path(), config.quick.clone()).await?;
        write_secret(self.sync_path(), config.sync.clone()).await?;
        if restart {
            return self.restart().await;
        }
        let sync = self.sync_path();
        let args = [Path::new("syncconf"), Path::new(INTERFACE), sync.as_path()];
        match run("wg", &self.wg, args, WG_LIMIT).await {
            Ok(_) => Ok(()),
            Err(e) => {
                tracing::warn!(error = %e, "wg syncconf failed, restarting the interface");
                self.restart().await
            }
        }
    }

    async fn stop(&self) -> Result<(), DomainError> {
        let ran = output(
            "systemctl",
            &self.systemctl,
            ["disable", "--now", &unit()],
            SYSTEMCTL_LIMIT,
        )
        .await?;
        if ran.ok || !self.link().await?.running {
            return Ok(());
        }
        Err(DomainError::external("systemctl", ran.stderr))
    }

    async fn foreign_interfaces(&self) -> Result<Vec<ForeignTunnel>, DomainError> {
        let ran = match output("wg", &self.wg, ["show", "all", "listen-port"], WG_LIMIT).await {
            Ok(ran) if ran.ok => ran,
            Ok(_) | Err(DomainError::Unavailable(_)) => return Ok(Vec::new()),
            Err(e) => return Err(e),
        };
        Ok(ran
            .stdout
            .lines()
            .filter_map(|line| {
                let (name, port) = line.split_once('\t')?;
                (name != INTERFACE).then(|| ForeignTunnel {
                    name: name.to_owned(),
                    image: None,
                    ports: port.trim().parse().ok().into_iter().collect(),
                    running: true,
                })
            })
            .collect())
    }

    async fn routes(&self) -> Result<Vec<HostRoute>, DomainError> {
        match tokio::fs::read_to_string(&self.route_table).await {
            Ok(table) => Ok(parse_routes(&table)),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(Vec::new()),
            Err(e) => Err(DomainError::external("routing table", e)),
        }
    }
}

#[cfg(test)]
#[path = "system_wireguard_tests.rs"]
mod tests;
