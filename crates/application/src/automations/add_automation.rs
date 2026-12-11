use std::sync::Arc;

use lar_domain::DomainError;
use lar_domain::automations::{AppControl, Automation, AutomationStore, NewAutomation};

/// Most automations one server keeps; each is checked every minute.
pub const MAX_AUTOMATIONS: usize = 50;

/// Use case: create an automation (on), after checking the app it names is installed.
#[derive(Clone)]
pub struct AddAutomation {
    store: Arc<dyn AutomationStore>,
    apps: Arc<dyn AppControl>,
}

impl std::fmt::Debug for AddAutomation {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("AddAutomation").finish_non_exhaustive()
    }
}

impl AddAutomation {
    pub fn new(store: Arc<dyn AutomationStore>, apps: Arc<dyn AppControl>) -> Self {
        Self { store, apps }
    }

    pub async fn execute(&self, new: NewAutomation) -> Result<Automation, DomainError> {
        if self.store.list().await?.len() >= MAX_AUTOMATIONS {
            return Err(DomainError::conflict("automation_limit", "too many automations")
                .with("max", MAX_AUTOMATIONS));
        }
        let named = [new.trigger.app(), new.action.app()];
        if named.iter().any(Option::is_some) {
            let installed = self.apps.statuses().await?;
            for app in named.into_iter().flatten() {
                if !installed.iter().any(|(id, _)| id == app) {
                    return Err(
                        DomainError::invalid("automation_app_unknown", "app is not installed")
                            .with("app", app.as_str()),
                    );
                }
            }
        }
        self.store.add(&new).await
    }
}

#[cfg(test)]
mod tests {
    use lar_domain::apps::{AppId, ContainerAction};
    use lar_domain::automations::{Action, AutomationName, Trigger};

    use super::super::fakes::World;
    use super::*;

    fn new(app: &str) -> NewAutomation {
        NewAutomation {
            name: AutomationName::new("x").unwrap(),
            trigger: Trigger::every(1).unwrap(),
            action: Action::App {
                app: AppId::parse(app).unwrap(),
                action: ContainerAction::Restart,
            },
        }
    }

    #[tokio::test]
    async fn only_installed_apps_and_up_to_the_limit() {
        let w = World::new();
        let e = w.adder().execute(new("jellyfin")).await.unwrap_err();
        assert_eq!(e.code(), Some("automation_app_unknown"));
        for _ in 0..MAX_AUTOMATIONS {
            w.adder().execute(new("immich")).await.unwrap();
        }
        let e = w.adder().execute(new("immich")).await.unwrap_err();
        assert_eq!(e.code(), Some("automation_limit"));
    }
}
