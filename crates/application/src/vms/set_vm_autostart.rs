use std::sync::Arc;

use lar_domain::DomainError;
use lar_domain::vms::{Hypervisor, VmName};

use super::ready_machine;

/// Use case: choose whether a machine starts with the server.
#[derive(Clone)]
pub struct SetVmAutostart {
    hv: Arc<dyn Hypervisor>,
}

impl std::fmt::Debug for SetVmAutostart {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("SetVmAutostart").finish_non_exhaustive()
    }
}

impl SetVmAutostart {
    pub fn new(hv: Arc<dyn Hypervisor>) -> Self {
        Self { hv }
    }

    pub async fn execute(&self, name: &VmName, on: bool) -> Result<(), DomainError> {
        let vm = ready_machine(self.hv.as_ref(), name).await?;
        if vm.autostart == on {
            return Ok(());
        }
        self.hv.set_autostart(name, on).await
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use lar_domain::vms::VmState;

    use super::super::fakes::FakeHypervisor;
    use super::*;

    #[tokio::test]
    async fn changes_only_when_different() {
        let hv = Arc::new(FakeHypervisor::with_vm("haos", VmState::Running));
        let set = SetVmAutostart::new(hv.clone());
        let name = VmName::parse("haos").unwrap();
        set.execute(&name, false).await.unwrap();
        set.execute(&name, true).await.unwrap();
        assert_eq!(*hv.calls.lock().unwrap(), ["autostart haos false"]);
    }
}
