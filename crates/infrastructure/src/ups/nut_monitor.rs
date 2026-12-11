//! Reads the UPS with `upsc`, from NUT's server on this machine.

use std::time::Duration;

use async_trait::async_trait;
use lar_domain::DomainError;
use lar_domain::ups::{UpsDevice, UpsMonitor};

use super::command::output;
use super::nut_parse;

const LIMIT: Duration = Duration::from_secs(10);

/// `upsc -l` lists the UPS names, `upsc <name>@localhost` reads one.
#[derive(Debug, Clone)]
pub struct NutMonitor {
    upsc: String,
}

impl Default for NutMonitor {
    fn default() -> Self {
        Self { upsc: "upsc".into() }
    }
}

impl NutMonitor {
    /// For tests: another `upsc`.
    pub fn with_program(upsc: &str) -> Self {
        Self { upsc: upsc.into() }
    }
}

#[async_trait]
impl UpsMonitor for NutMonitor {
    async fn read(&self) -> Result<Option<UpsDevice>, DomainError> {
        let list = output(&self.upsc, ["-l", "localhost"], LIMIT).await?;
        // upsd not running or no UPS in its config: nothing to read yet.
        let Some(name) = list
            .ok
            .then(|| {
                list.stdout
                    .lines()
                    .map(str::trim)
                    .find(|l| !l.is_empty())
                    .map(str::to_owned)
            })
            .flatten()
        else {
            return Ok(None);
        };
        let ran = output(&self.upsc, [format!("{name}@localhost")], LIMIT).await?;
        if !ran.ok {
            return Ok(None);
        }
        let (reading, model) = nut_parse::reading(&ran.stdout);
        Ok(Some(UpsDevice { name, model, reading }))
    }
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]

    use std::os::unix::fs::PermissionsExt;

    use super::*;

    #[tokio::test]
    async fn reads_the_first_ups_or_says_nut_is_missing() {
        let dir = tempfile::tempdir().unwrap();
        let fake = dir.path().join("upsc");
        let script = "#!/bin/sh\nif [ \"$1\" = -l ]; then echo lar; else printf 'battery.charge: 55\\nups.status: OB\\n'; fi\n";
        std::fs::write(&fake, script).unwrap();
        std::fs::set_permissions(&fake, std::fs::Permissions::from_mode(0o755)).unwrap();
        let device = NutMonitor::with_program(fake.to_str().unwrap())
            .read()
            .await
            .unwrap()
            .unwrap();
        assert_eq!(
            (
                device.name.as_str(),
                device.reading.charge,
                device.reading.on_battery
            ),
            ("lar", Some(55), true)
        );
        let missing = NutMonitor::with_program("/nonexistent/upsc")
            .read()
            .await
            .unwrap_err();
        assert_eq!(missing.code(), Some("ups_nut_missing"));
    }
}
