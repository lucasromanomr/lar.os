//! Use cases of the Virtual Machines app: see what the host supports and the
//! machines it runs, and act on them (`docs/features/virtual-machines.md`).

mod change_vm_power;
mod delete_vm;
#[cfg(test)]
mod fakes;
mod get_vms;
mod set_vm_autostart;

use lar_domain::DomainError;
use lar_domain::vms::{Hypervisor, Vm, VmName, VmSupport};

pub use change_vm_power::ChangeVmPower;
pub use delete_vm::DeleteVm;
pub use get_vms::{GetVms, VmsOverview};
pub use set_vm_autostart::SetVmAutostart;

/// The machine called `name`, once the host is known to run machines.
/// A host that cannot is `vms_not_ready` (503), naming its first problem.
async fn ready_machine(hv: &dyn Hypervisor, name: &VmName) -> Result<Vm, DomainError> {
    let support = VmSupport::assess(&hv.facts().await?);
    if let Some(first) = support.problems.first() {
        return Err(DomainError::unavailable_rule(
            "vms_not_ready",
            format!("this server cannot run virtual machines yet ({})", first.code()),
        )
        .with("problem", first.code()));
    }
    hv.list()
        .await?
        .into_iter()
        .find(|vm| &vm.name == name)
        .ok_or_else(|| DomainError::NotFound(format!("machine {name}")))
}
