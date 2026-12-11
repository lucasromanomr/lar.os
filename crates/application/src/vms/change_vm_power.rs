use std::sync::Arc;

use lar_domain::DomainError;
use lar_domain::vms::{Hypervisor, PowerAction, VmName, check_power};

use super::ready_machine;

/// Use case: start, shut down, force off or restart a machine.
#[derive(Clone)]
pub struct ChangeVmPower {
    hv: Arc<dyn Hypervisor>,
}

impl std::fmt::Debug for ChangeVmPower {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("ChangeVmPower").finish_non_exhaustive()
    }
}

impl ChangeVmPower {
    pub fn new(hv: Arc<dyn Hypervisor>) -> Self {
        Self { hv }
    }

    pub async fn execute(&self, name: &VmName, action: PowerAction) -> Result<(), DomainError> {
        let vm = ready_machine(self.hv.as_ref(), name).await?;
        check_power(name, vm.state, action)?;
        self.hv.power(name, action).await
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use lar_domain::vms::VmState;

    use super::super::fakes::FakeHypervisor;
    use super::*;

    fn name(n: &str) -> VmName {
        VmName::parse(n).unwrap()
    }

    #[tokio::test]
    async fn starts_a_stopped_machine() {
        let hv = Arc::new(FakeHypervisor::with_vm("haos", VmState::ShutOff));
        ChangeVmPower::new(hv.clone())
            .execute(&name("haos"), PowerAction::Start)
            .await
            .unwrap();
        assert_eq!(*hv.calls.lock().unwrap(), ["power haos Start"]);
    }

    #[tokio::test]
    async fn refuses_what_does_not_fit_and_unknown_machines() {
        let hv = Arc::new(FakeHypervisor::with_vm("haos", VmState::ShutOff));
        let power = ChangeVmPower::new(hv.clone());
        let e = power
            .execute(&name("haos"), PowerAction::Shutdown)
            .await
            .unwrap_err();
        assert_eq!(e.code(), Some("vm_not_running"));
        let e = power
            .execute(&name("other"), PowerAction::Start)
            .await
            .unwrap_err();
        assert!(matches!(e, DomainError::NotFound(_)));
        assert!(hv.calls.lock().unwrap().is_empty());
    }

    #[tokio::test]
    async fn refuses_everything_while_the_host_is_not_ready() {
        let hv = FakeHypervisor::with_vm("haos", VmState::ShutOff);
        hv.facts.lock().unwrap().kvm_device = false;
        let e = ChangeVmPower::new(Arc::new(hv))
            .execute(&name("haos"), PowerAction::Start)
            .await
            .unwrap_err();
        assert_eq!(e.code(), Some("vms_not_ready"));
    }
}
