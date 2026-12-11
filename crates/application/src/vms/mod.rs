//! Use cases of the Virtual Machines app: see what the host supports and the
//! machines it runs, and act on them (`docs/features/virtual-machines.md`).

mod change_vm_power;
mod create_vm;
#[cfg(test)]
mod create_vm_tests;
mod creation_board;
mod delete_vm;
mod dismiss_vm_creation;
#[cfg(test)]
mod fakes;
mod get_vms;
mod open_vm_console;
mod set_vm_autostart;

use lar_domain::DomainError;
use lar_domain::vms::{Hypervisor, Vm, VmName, VmSupport};

pub use change_vm_power::ChangeVmPower;
pub use create_vm::CreateVm;
pub use creation_board::CreationBoard;
pub use delete_vm::DeleteVm;
pub use dismiss_vm_creation::DismissVmCreation;
pub use get_vms::{GetVms, VmsOverview};
pub use open_vm_console::OpenVmConsole;
pub use set_vm_autostart::SetVmAutostart;

/// A host that cannot run machines is `vms_not_ready` (503), naming its first problem.
fn require_ready(support: &VmSupport) -> Result<(), DomainError> {
    match support.problems.first() {
        None => Ok(()),
        Some(first) => Err(DomainError::unavailable_rule(
            "vms_not_ready",
            format!("this server cannot run virtual machines yet ({})", first.code()),
        )
        .with("problem", first.code())),
    }
}

/// The machine called `name`, once the host is known to run machines.
async fn ready_machine(hv: &dyn Hypervisor, name: &VmName) -> Result<Vm, DomainError> {
    require_ready(&VmSupport::assess(&hv.facts().await?))?;
    hv.list()
        .await?
        .into_iter()
        .find(|vm| &vm.name == name)
        .ok_or_else(|| DomainError::NotFound(format!("machine {name}")))
}
