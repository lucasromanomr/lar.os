use std::sync::Arc;

use lar_domain::DomainError;
use lar_domain::automations::{AutomationStore, Outcome};

use super::Runner;

/// Use case: "Run now". Runs the action at once, even when the automation is off, and
/// records it like a scheduled run.
#[derive(Clone)]
pub struct RunAutomation {
    store: Arc<dyn AutomationStore>,
    runner: Runner,
}

impl std::fmt::Debug for RunAutomation {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("RunAutomation").finish_non_exhaustive()
    }
}

impl RunAutomation {
    pub fn new(store: Arc<dyn AutomationStore>, runner: Runner) -> Self {
        Self { store, runner }
    }

    pub async fn execute(&self, id: i64) -> Result<Outcome, DomainError> {
        let a = self.store.get(id).await?;
        self.runner.run(&a).await
    }
}

#[cfg(test)]
mod tests {
    use lar_domain::automations::{Action, AutomationName, AutomationPatch, NewAutomation, Trigger};

    use super::super::fakes::World;
    use super::*;

    #[tokio::test]
    async fn runs_even_when_off() {
        let w = World::new();
        let a = w
            .add(NewAutomation {
                name: AutomationName::new("Ping").unwrap(),
                trigger: Trigger::every(24).unwrap(),
                action: Action::Notify,
            })
            .await;
        w.store
            .update(
                a.id,
                &AutomationPatch {
                    enabled: Some(false),
                    ..Default::default()
                },
            )
            .await
            .unwrap();
        let run = RunAutomation::new(w.store.clone(), w.runner());
        assert!(run.execute(a.id).await.unwrap().error.is_none());
        assert_eq!(w.sent()[0].code, "automation_reminder");
        assert!(run.execute(99).await.is_err());
    }
}
