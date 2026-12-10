use std::sync::Arc;

use lar_domain::DomainError;
use lar_domain::power::{PowerAction, PowerControl};

use super::PowerActionGate;

/// Use case: restart or shut down the server. Checks the confirmation and
/// reserves the single pending slot; the caller runs the returned action
/// when it is ready (after the HTTP answer has gone out).
#[derive(Clone)]
pub struct RequestPowerAction {
    control: Arc<dyn PowerControl>,
    gate: PowerActionGate,
}

impl std::fmt::Debug for RequestPowerAction {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("RequestPowerAction").finish_non_exhaustive()
    }
}

impl RequestPowerAction {
    pub fn new(control: Arc<dyn PowerControl>, gate: PowerActionGate) -> Self {
        Self { control, gate }
    }

    /// `Invalid` without confirmation, `Conflict` while another action is pending.
    pub fn execute(&self, action: PowerAction, confirmed: bool) -> Result<PendingPowerAction, DomainError> {
        if !confirmed {
            return Err(DomainError::Invalid(format!(
                "confirm the {} with {{ \"confirm\": true }}",
                action.as_str()
            )));
        }
        if !self.gate.try_take() {
            return Err(DomainError::Conflict(
                "a restart or shutdown is already pending".into(),
            ));
        }
        Ok(PendingPowerAction {
            action,
            control: self.control.clone(),
            gate: self.gate.clone(),
            accepted: false,
        })
    }
}

/// A reserved action, not yet run. Dropping it without a successful run
/// frees the slot, so a failed or abandoned action never blocks the next one.
pub struct PendingPowerAction {
    action: PowerAction,
    control: Arc<dyn PowerControl>,
    gate: PowerActionGate,
    accepted: bool,
}

impl std::fmt::Debug for PendingPowerAction {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("PendingPowerAction")
            .field("action", &self.action)
            .finish_non_exhaustive()
    }
}

impl PendingPowerAction {
    /// The reserved action.
    pub fn action(&self) -> PowerAction {
        self.action
    }

    /// Asks the machine to act. On success the slot stays taken: the machine is going down.
    pub async fn run(mut self) -> Result<(), DomainError> {
        self.control.run(self.action).await?;
        self.accepted = true;
        Ok(())
    }
}

impl Drop for PendingPowerAction {
    fn drop(&mut self) {
        if !self.accepted {
            self.gate.release();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::super::fakes::FakePower;
    use super::*;

    fn setup(fail: bool) -> (RequestPowerAction, Arc<FakePower>, PowerActionGate) {
        let power = Arc::new(FakePower::new(fail));
        let gate = PowerActionGate::default();
        (RequestPowerAction::new(power.clone(), gate.clone()), power, gate)
    }

    #[tokio::test]
    async fn needs_confirmation() {
        let (request, power, gate) = setup(false);
        let err = request.execute(PowerAction::Restart, false).unwrap_err();
        assert!(matches!(err, DomainError::Invalid(_)), "{err:?}");
        assert!(!gate.is_pending());
        assert!(power.runs().is_empty());
    }

    #[tokio::test]
    async fn runs_once_and_refuses_a_second_while_pending() {
        let (request, power, gate) = setup(false);
        let pending = request.execute(PowerAction::Restart, true).unwrap();
        assert!(gate.is_pending());
        let err = request.execute(PowerAction::Shutdown, true).unwrap_err();
        assert!(matches!(err, DomainError::Conflict(_)), "{err:?}");
        pending.run().await.unwrap();
        assert_eq!(power.runs(), [PowerAction::Restart]);
        assert!(gate.is_pending(), "the machine is going down: stays pending");
        assert!(request.execute(PowerAction::Restart, true).is_err());
    }

    #[tokio::test]
    async fn a_failed_or_dropped_action_frees_the_slot() {
        let (request, _, gate) = setup(true);
        let pending = request.execute(PowerAction::Shutdown, true).unwrap();
        assert!(pending.run().await.is_err());
        assert!(!gate.is_pending());

        let pending = request.execute(PowerAction::Shutdown, true).unwrap();
        drop(pending);
        assert!(!gate.is_pending());
        assert!(request.execute(PowerAction::Shutdown, true).is_ok());
    }

    #[tokio::test(flavor = "multi_thread", worker_threads = 4)]
    async fn concurrent_requests_let_exactly_one_through() {
        let (request, power, _) = setup(false);
        let mut tasks = Vec::new();
        for _ in 0..32 {
            let request = request.clone();
            tasks.push(tokio::spawn(async move {
                match request.execute(PowerAction::Restart, true) {
                    Ok(pending) => pending.run().await.map(|()| true),
                    Err(DomainError::Conflict(_)) => Ok(false),
                    Err(e) => Err(e),
                }
            }));
        }
        let mut winners = 0;
        for t in tasks {
            if t.await.unwrap().unwrap() {
                winners += 1;
            }
        }
        assert_eq!(winners, 1);
        assert_eq!(power.runs().len(), 1);
    }
}
