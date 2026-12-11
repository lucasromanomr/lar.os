//! Installs NUT and sets it up, standalone, for the first UPS found on USB.
//!
//! Writes `nut.conf` (`MODE=standalone`), `ups.conf` (one `[lar]` section) and `upsd.conf`
//! (listen on loopback only), keeping any earlier file as `<name>.before-lar`, then restarts the
//! drivers and the server. A machine where NUT already knows a UPS is never touched: the screen
//! only offers the setup when `upsc -l` lists nothing.

use std::path::PathBuf;
use std::time::Duration;

use async_trait::async_trait;
use lar_domain::DomainError;
use lar_domain::ups::UpsSetup;

use super::command::output;
use super::nut_parse::{self, Found};

/// NUT's name for the UPS LarOS sets up.
pub const NAME: &str = "lar";
const APT_LIMIT: Duration = Duration::from_secs(600);
const LIMIT: Duration = Duration::from_secs(60);

/// The real machine: `/etc/nut` and the system's tools.
#[derive(Debug, Clone)]
pub struct NutSetup {
    etc: PathBuf,
}

impl Default for NutSetup {
    fn default() -> Self {
        Self {
            etc: PathBuf::from("/etc/nut"),
        }
    }
}

fn ups_conf(found: &Found) -> String {
    let mut text = format!(
        "# Written by LarOS.\n[{NAME}]\n\tdriver = \"{}\"\n\tport = \"{}\"\n",
        found.driver, found.port
    );
    for (key, value) in [("vendorid", &found.vendorid), ("productid", &found.productid)] {
        if let Some(v) = value {
            text.push_str(&format!("\t{key} = \"{v}\"\n"));
        }
    }
    text.push_str("\tdesc = \"LarOS UPS\"\n");
    text
}

impl NutSetup {
    async fn install(&self) -> Result<(), DomainError> {
        let install = [
            "install",
            "-y",
            "--no-install-recommends",
            "nut-server",
            "nut-client",
        ];
        if output("apt-get", install, APT_LIMIT).await?.ok {
            return Ok(());
        }
        // Package lists may be stale or missing: refresh once and try again.
        output("apt-get", ["update"], APT_LIMIT).await?;
        if output("apt-get", install, APT_LIMIT).await?.ok {
            return Ok(());
        }
        Err(DomainError::external(
            "nut",
            "apt-get could not install nut-server",
        ))
    }

    async fn write(&self, name: &str, text: &str) -> Result<(), DomainError> {
        let path = self.etc.join(name);
        if tokio::fs::try_exists(&path).await.unwrap_or(false) {
            let _ = tokio::fs::copy(&path, self.etc.join(format!("{name}.before-lar"))).await;
        }
        tokio::fs::write(&path, text)
            .await
            .map_err(|e| DomainError::external("nut config", e))
    }
}

#[async_trait]
impl UpsSetup for NutSetup {
    async fn configure(&self) -> Result<String, DomainError> {
        if output("nut-scanner", ["-h"], LIMIT).await.is_err() {
            self.install().await?;
        }
        let scan = output("nut-scanner", ["-U", "-q"], LIMIT).await?;
        let found = nut_parse::first_found(&scan.stdout)
            .ok_or_else(|| DomainError::invalid("ups_not_found", "no UPS answered on USB"))?;
        tokio::fs::create_dir_all(&self.etc)
            .await
            .map_err(|e| DomainError::external("nut config", e))?;
        self.write("nut.conf", "# Written by LarOS.\nMODE=standalone\n")
            .await?;
        self.write("ups.conf", &ups_conf(&found)).await?;
        self.write(
            "upsd.conf",
            "# Written by LarOS: answer only on this machine.\nLISTEN 127.0.0.1 3493\n",
        )
        .await?;
        // NUT 2.8 makes one driver unit per section; older releases start drivers with the server.
        let _ = output("systemctl", ["restart", "nut-driver-enumerator.service"], LIMIT).await;
        let _ = output("systemctl", ["restart", "nut-driver.target"], LIMIT).await;
        let _ = output("systemctl", ["enable", "nut-server.service"], LIMIT).await;
        if !output("systemctl", ["restart", "nut-server.service"], LIMIT)
            .await?
            .ok
        {
            return Err(DomainError::external("nut", "nut-server did not start"));
        }
        Ok(NAME.to_owned())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ups_conf_has_one_section() {
        let found = Found {
            driver: "usbhid-ups".into(),
            port: "auto".into(),
            vendorid: Some("051D".into()),
            productid: None,
        };
        let text = ups_conf(&found);
        assert!(
            text.contains("[lar]\n\tdriver = \"usbhid-ups\"\n\tport = \"auto\"\n\tvendorid = \"051D\"\n")
        );
        assert!(!text.contains("productid"));
    }
}
