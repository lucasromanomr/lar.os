use std::sync::Arc;

use lar_domain::DomainError;
use lar_domain::vms::{Hypervisor, Vm, VmCreation, VmSupport};

use super::CreationBoard;

/// What the app shows: the host's support and, when ready, its machines.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VmsOverview {
    pub support: VmSupport,
    pub machines: Vec<Vm>,
    /// Machines being made, or whose making failed.
    pub creating: Vec<VmCreation>,
}

/// Use case: read the host's support and list the machines.
#[derive(Clone)]
pub struct GetVms {
    hv: Arc<dyn Hypervisor>,
    board: Arc<CreationBoard>,
}

impl std::fmt::Debug for GetVms {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("GetVms").finish_non_exhaustive()
    }
}

impl GetVms {
    pub fn new(hv: Arc<dyn Hypervisor>, board: Arc<CreationBoard>) -> Self {
        Self { hv, board }
    }

    /// The list is asked for only when libvirt answers, so a host without it
    /// still gets its support card instead of an error.
    pub async fn execute(&self) -> Result<VmsOverview, DomainError> {
        let support = VmSupport::assess(&self.hv.facts().await?);
        let machines = if support.ready() {
            self.hv.list().await?
        } else {
            Vec::new()
        };
        Ok(VmsOverview {
            support,
            machines,
            creating: self.board.list(),
        })
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::super::fakes::FakeHypervisor;
    use super::*;

    #[tokio::test]
    async fn lists_machines_on_a_ready_host() {
        let hv = Arc::new(FakeHypervisor::with_vm("haos", lar_domain::vms::VmState::Running));
        let overview = GetVms::new(hv, Arc::default()).execute().await.unwrap();
        assert!(overview.support.ready());
        assert_eq!(overview.machines.len(), 1);
    }

    #[tokio::test]
    async fn a_host_without_libvirt_shows_only_its_problems() {
        let hv = FakeHypervisor::with_vm("haos", lar_domain::vms::VmState::Running);
        hv.facts.lock().unwrap().virsh = false;
        let overview = GetVms::new(Arc::new(hv), Arc::default()).execute().await.unwrap();
        assert!(!overview.support.ready());
        assert!(overview.machines.is_empty());
    }
}
