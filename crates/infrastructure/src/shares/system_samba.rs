use std::path::PathBuf;
use std::time::Duration;

use async_trait::async_trait;
use lar_domain::DomainError;
use lar_domain::shares::SambaService;

use super::command::run;

/// How long `smbcontrol` may take to reach the server.
const SMBCONTROL_LIMIT: Duration = Duration::from_secs(10);

/// The Samba server on this machine, through `smbcontrol`.
#[derive(Debug, Clone)]
pub struct SystemSamba {
    /// Where `smbd` may be installed; any one present means Samba is installed.
    smbd: Vec<PathBuf>,
}

impl Default for SystemSamba {
    fn default() -> Self {
        Self {
            smbd: ["/usr/sbin/smbd", "/usr/local/sbin/smbd", "/sbin/smbd"]
                .into_iter()
                .map(PathBuf::from)
                .collect(),
        }
    }
}

impl SystemSamba {
    /// Looks for `smbd` at these paths instead of the usual ones.
    pub fn with_smbd_paths(smbd: Vec<PathBuf>) -> Self {
        Self { smbd }
    }
}

#[async_trait]
impl SambaService for SystemSamba {
    async fn installed(&self) -> bool {
        for path in &self.smbd {
            if tokio::fs::try_exists(path).await.unwrap_or(false) {
                return true;
            }
        }
        false
    }

    async fn running(&self) -> bool {
        matches!(
            run("smbcontrol", ["smbd", "ping"], None, SMBCONTROL_LIMIT).await,
            Ok(out) if out.success()
        )
    }

    async fn reload(&self) -> Result<(), DomainError> {
        let out = run("smbcontrol", ["smbd", "reload-config"], None, SMBCONTROL_LIMIT).await?;
        if !out.success() {
            return Err(DomainError::external("smbcontrol", out.stderr));
        }
        Ok(())
    }

    async fn close_share(&self, name: &str) -> Result<(), DomainError> {
        let out = run(
            "smbcontrol",
            ["smbd", "close-share", name],
            None,
            SMBCONTROL_LIMIT,
        )
        .await?;
        if !out.success() {
            return Err(DomainError::external("smbcontrol", out.stderr));
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn installed_when_smbd_is_found() {
        let tmp = tempfile::tempdir().unwrap();
        let smbd = tmp.path().join("smbd");
        let samba = SystemSamba::with_smbd_paths(vec![tmp.path().join("missing"), smbd.clone()]);
        assert!(!samba.installed().await);
        std::fs::write(&smbd, "").unwrap();
        assert!(samba.installed().await);
    }

    #[tokio::test]
    async fn without_samba_is_not_running_and_cannot_reload() {
        let samba = SystemSamba::with_smbd_paths(vec![]);
        if samba.installed().await {
            return;
        }
        // On a machine without smbcontrol (CI, this container) nothing crashes.
        if !std::path::Path::new("/usr/bin/smbcontrol").exists() {
            assert!(!samba.running().await);
            assert!(samba.reload().await.is_err());
        }
    }
}
