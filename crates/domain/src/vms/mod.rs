//! Virtual machines run by libvirt with QEMU/KVM: whether this host can run
//! them, the machines themselves and the rules for acting on them
//! (`docs/features/virtual-machines.md`).

mod hypervisor;
mod support;
mod vm;
mod vm_name;

pub use hypervisor::Hypervisor;
pub use support::{HostArch, HostFacts, VmProblem, VmSupport};
pub use vm::{PowerAction, Vm, VmState, check_delete, check_power};
pub use vm_name::VmName;
