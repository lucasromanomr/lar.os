//! Use case: the updater's status, without asking GitHub.

use lar_domain::DomainError;

use super::{UpdateStatus, UpdatesDeps, status};

/// Use case: what runs, what is newest on the channel and what the updater does.
#[derive(Debug, Clone)]
pub struct GetUpdateStatus {
    deps: UpdatesDeps,
}

impl GetUpdateStatus {
    pub fn new(deps: UpdatesDeps) -> Self {
        Self { deps }
    }

    pub async fn execute(&self) -> Result<UpdateStatus, DomainError> {
        status::read(&self.deps).await
    }
}

#[cfg(test)]
mod tests {
    use lar_domain::settings::{SettingsPatch, UpdateChannel};
    use lar_domain::updates::UpdateState;

    use super::super::fakes::World;
    use super::*;

    #[tokio::test]
    async fn shows_the_channel_choice_from_what_was_found() {
        let world = World::new("0.2.0");
        world.found(&[("v0.2.0", false), ("v0.3.0-beta.1", true)]);
        let get = GetUpdateStatus::new(world.deps());
        let s = get.execute().await.unwrap();
        assert!(s.enabled);
        assert_eq!(s.channel, UpdateChannel::Stable);
        assert_eq!(s.latest.unwrap().version.to_string(), "0.2.0");
        assert!(!s.update_available);
        assert_eq!(s.state, UpdateState::Idle);

        world.settings.save_now(SettingsPatch {
            update_channel: Some(UpdateChannel::Beta),
            auto_install_updates: Some(true),
            ..SettingsPatch::default()
        });
        let s = get.execute().await.unwrap();
        assert_eq!(s.latest.unwrap().version.to_string(), "0.3.0-beta.1");
        assert!(s.update_available);
        assert!(s.auto_install);
    }

    #[tokio::test]
    async fn answers_with_updates_off() {
        let world = World::new("0.2.0");
        let s = GetUpdateStatus::new(world.disabled()).execute().await.unwrap();
        assert!(!s.enabled);
        assert!(s.latest.is_none());
    }
}
