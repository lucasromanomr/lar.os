use std::sync::Arc;

use lar_domain::DomainError;
use lar_domain::vms::{Hypervisor, VmName, check_delete};

use super::ready_machine;

/// Use case: delete a stopped machine, with or without its disks.
#[derive(Clone)]
pub struct DeleteVm {
    hv: Arc<dyn Hypervisor>,
}

impl std::fmt::Debug for DeleteVm {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("DeleteVm").finish_non_exhaustive()
    }
}

impl DeleteVm {
    pub fn new(hv: Arc<dyn Hypervisor>) -> Self {
        Self { hv }
    }

    pub async fn execute(&self, name: &VmName, keep_disks: bool) -> Result<(), DomainError> {
        let vm = ready_machine(self.hv.as_ref(), name).await?;
        check_delete(&vm)?;
        self.hv.delete(name, keep_disks).await
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use lar_domain::vms::VmState;

    use super::super::fakes::FakeHypervisor;
    use super::*;

    #[tokio::test]
    async fn deletes_only_stopped_machines() {
        let name = VmName::parse("haos").unwrap();
        let hv = Arc::new(FakeHypervisor::with_vm("haos", VmState::Running));
        let e = DeleteVm::new(hv.clone()).execute(&name, false).await.unwrap_err();
        assert_eq!(e.code(), Some("vm_running"));
        let hv = Arc::new(FakeHypervisor::with_vm("haos", VmState::ShutOff));
        DeleteVm::new(hv.clone()).execute(&name, true).await.unwrap();
        assert_eq!(*hv.calls.lock().unwrap(), ["delete haos keep=true"]);
    }
}
