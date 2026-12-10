use std::path::PathBuf;
use std::time::Duration;

use async_trait::async_trait;
use lar_domain::DomainError;
use lar_domain::power::{PowerAction, PowerControl};

use super::command::run;

/// `systemctl` answers right away; the shutdown itself goes on without it.
const LIMIT: Duration = Duration::from_secs(30);

/// Restarts and powers off through `systemctl reboot` / `systemctl poweroff`.
#[derive(Debug, Clone)]
pub struct SystemctlPower {
    program: PathBuf,
}

impl SystemctlPower {
    /// Uses another program in place of `systemctl` (tests point it at a harmless one).
    pub fn new(program: impl Into<PathBuf>) -> Self {
        Self {
            program: program.into(),
        }
    }

    /// The real `systemctl` from `PATH`.
    pub fn system() -> Self {
        Self::new("systemctl")
    }
}

/// The `systemctl` verb for each action.
fn verb(action: PowerAction) -> &'static str {
    match action {
        PowerAction::Restart => "reboot",
        PowerAction::Shutdown => "poweroff",
    }
}

#[async_trait]
impl PowerControl for SystemctlPower {
    async fn run(&self, action: PowerAction) -> Result<(), DomainError> {
        tracing::warn!(action = action.as_str(), "powering the machine down");
        run("systemctl", &self.program, [verb(action)], LIMIT)
            .await
            .map(drop)
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;

    #[test]
    fn maps_actions_to_verbs() {
        assert_eq!(verb(PowerAction::Restart), "reboot");
        assert_eq!(verb(PowerAction::Shutdown), "poweroff");
    }

    // Never the real systemctl: `echo` stands in and only prints its argument.
    #[tokio::test]
    async fn runs_the_program_and_reports_failures() {
        SystemctlPower::new("echo")
            .run(PowerAction::Restart)
            .await
            .unwrap();
        let e = SystemctlPower::new("false")
            .run(PowerAction::Shutdown)
            .await
            .unwrap_err();
        assert!(matches!(e, DomainError::External { .. }), "{e:?}");
        let e = SystemctlPower::new("lar-no-systemctl")
            .run(PowerAction::Shutdown)
            .await
            .unwrap_err();
        assert!(matches!(e, DomainError::Unavailable("systemctl")), "{e:?}");
    }
}
