use std::io::Write;
use std::path::{Path, PathBuf};
use std::time::Duration;

use async_trait::async_trait;
use lar_domain::DomainError;
use lar_domain::ssh::{SshService, SshStatus};

use super::command::{output, run};
use super::tailnet_rule::{INSIDE, OUTSIDE, RULE, denies_everyone};

/// How long `systemctl` may take to start, stop or reload the service.
const SYSTEMCTL_LIMIT: Duration = Duration::from_secs(30);
/// How long `sshd -t`/`-T` may take to read the configuration.
const SSHD_LIMIT: Duration = Duration::from_secs(10);

/// The OpenSSH server of this machine. The unit is `ssh.service` on Debian
/// and Raspberry Pi OS and `sshd.service` elsewhere; Debian's optional
/// `ssh.socket` (socket activation) counts as running too.
#[derive(Debug, Clone)]
pub struct SystemSsh {
    /// Where `sshd` may be installed; the first one found is used.
    sshd: Vec<PathBuf>,
    systemctl: PathBuf,
    /// LarOS's tailnet rule file.
    rule: PathBuf,
}

impl Default for SystemSsh {
    fn default() -> Self {
        Self {
            sshd: ["/usr/sbin/sshd", "/usr/local/sbin/sshd", "/sbin/sshd"]
                .into_iter()
                .map(PathBuf::from)
                .collect(),
            systemctl: "systemctl".into(),
            rule: "/etc/ssh/sshd_config.d/10-lar-tailnet.conf".into(),
        }
    }
}

impl SystemSsh {
    /// Uses these programs and this rule file instead of the system ones (tests).
    pub fn with_paths(sshd: Vec<PathBuf>, systemctl: PathBuf, rule: PathBuf) -> Self {
        Self {
            sshd,
            systemctl,
            rule,
        }
    }

    async fn sshd(&self) -> Option<&Path> {
        for path in &self.sshd {
            if tokio::fs::try_exists(path).await.unwrap_or(false) {
                return Some(path);
            }
        }
        None
    }

    async fn systemctl(&self, args: &[&str]) -> Result<String, DomainError> {
        run("systemctl", &self.systemctl, args, SYSTEMCTL_LIMIT).await
    }

    /// `ssh` when the machine knows that unit, else `sshd`.
    async fn service(&self) -> Result<&'static str, DomainError> {
        let state = self
            .systemctl(&["show", "--property=LoadState", "--value", "ssh.service"])
            .await?;
        Ok(if state.trim() == "loaded" { "ssh" } else { "sshd" })
    }

    /// `ssh.socket`, when the machine has it.
    async fn socket(&self) -> Result<Option<&'static str>, DomainError> {
        let state = self
            .systemctl(&["show", "--property=LoadState", "--value", "ssh.socket"])
            .await?;
        Ok((state.trim() == "loaded").then_some("ssh.socket"))
    }

    /// The answer of `systemctl <verb> <unit>` (`is-active`, `is-enabled`), whatever the exit code.
    async fn ask(&self, verb: &str, unit: &str) -> Result<String, DomainError> {
        let ran = output("systemctl", &self.systemctl, [verb, unit], SYSTEMCTL_LIMIT).await?;
        Ok(ran.stdout.trim().to_owned())
    }

    async fn is(&self, verb: &str, answer: &str, units: &[&str]) -> Result<bool, DomainError> {
        for unit in units {
            if self.ask(verb, unit).await? == answer {
                return Ok(true);
            }
        }
        Ok(false)
    }

    async fn units(&self) -> Result<Vec<&'static str>, DomainError> {
        let mut units = vec![self.service().await?];
        units.extend(self.socket().await?);
        Ok(units)
    }

    /// Writes the rule next to its final place and renames it, so `sshd` never reads half a file.
    async fn write_rule(&self) -> Result<(), DomainError> {
        let path = self.rule.clone();
        tokio::task::spawn_blocking(move || {
            let dir = path.parent().unwrap_or(Path::new("/"));
            let mut tmp = tempfile::Builder::new().prefix(".lar-").tempfile_in(dir)?;
            tmp.write_all(RULE.as_bytes())?;
            tmp.as_file().sync_all()?;
            set_mode(tmp.path())?;
            tmp.persist(&path).map_err(|e| e.error)?;
            Ok::<_, std::io::Error>(())
        })
        .await
        .map_err(|e| DomainError::external("sshd config", e))?
        .map_err(|e| DomainError::external("sshd config", e))
    }

    async fn remove_rule(&self) -> Result<(), DomainError> {
        match tokio::fs::remove_file(&self.rule).await {
            Err(e) if e.kind() != std::io::ErrorKind::NotFound => {
                Err(DomainError::external("sshd config", e))
            }
            _ => Ok(()),
        }
    }

    /// Proves `sshd` accepts the configuration and really refuses an outside
    /// address while it lets a tailnet one in.
    async fn check_rule(&self, sshd: &Path) -> Result<(), DomainError> {
        run("sshd", sshd, ["-t"], SSHD_LIMIT).await?;
        let outside = run("sshd", sshd, ["-T", "-C", OUTSIDE], SSHD_LIMIT).await?;
        let inside = run("sshd", sshd, ["-T", "-C", INSIDE], SSHD_LIMIT).await?;
        if !denies_everyone(&outside) || denies_everyone(&inside) {
            return Err(DomainError::unavailable_rule(
                "ssh_config_not_included",
                format!(
                    "sshd does not apply {}; its main configuration must include sshd_config.d",
                    self.rule.display()
                ),
            ));
        }
        Ok(())
    }

    /// Reloads a running service so new sign-ins follow the rule; open sessions stay.
    /// A socket-activated server reads the configuration on every connection.
    async fn reload_if_running(&self) -> Result<(), DomainError> {
        let service = self.service().await?;
        if self.ask("is-active", service).await? == "active" {
            self.systemctl(&["reload", service]).await?;
        }
        Ok(())
    }
}

/// `0644`, as every file in `/etc/ssh/sshd_config.d`.
fn set_mode(path: &Path) -> std::io::Result<()> {
    use std::os::unix::fs::PermissionsExt;
    std::fs::set_permissions(path, std::fs::Permissions::from_mode(0o644))
}

#[async_trait]
impl SshService for SystemSsh {
    async fn status(&self) -> Result<SshStatus, DomainError> {
        let tailnet_only = tokio::fs::try_exists(&self.rule).await.unwrap_or(false);
        if self.sshd().await.is_none() {
            return Ok(SshStatus {
                tailnet_only,
                ..SshStatus::default()
            });
        }
        let units = self.units().await?;
        Ok(SshStatus {
            installed: true,
            running: self.is("is-active", "active", &units).await?,
            enabled_at_boot: self.is("is-enabled", "enabled", &units).await?,
            tailnet_only,
        })
    }

    async fn set_running(&self, on: bool) -> Result<(), DomainError> {
        let service = self.service().await?;
        if on {
            self.systemctl(&["enable", "--now", service]).await?;
            return Ok(());
        }
        if let Some(socket) = self.socket().await? {
            self.systemctl(&["disable", "--now", socket]).await?;
        }
        self.systemctl(&["disable", "--now", service]).await?;
        Ok(())
    }

    async fn set_tailnet_only(&self, on: bool) -> Result<(), DomainError> {
        let Some(sshd) = self.sshd().await else {
            return Err(DomainError::Unavailable("sshd"));
        };
        if !on {
            self.remove_rule().await?;
            return self.reload_if_running().await;
        }
        self.write_rule().await?;
        if let Err(e) = self.check_rule(sshd).await {
            // Never leave a rule behind that sshd rejects or ignores.
            self.remove_rule().await?;
            return Err(e);
        }
        self.reload_if_running().await
    }
}

#[cfg(test)]
#[path = "system_ssh_tests.rs"]
mod tests;
