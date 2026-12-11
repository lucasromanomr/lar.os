//! Virtual machines run by libvirt with QEMU/KVM: whether this host can run
//! them, the machines themselves and the rules for acting on them
//! (`docs/features/virtual-machines.md`).

mod console;
mod creation;
mod hypervisor;
mod plan;
mod spec;
mod support;
mod vm;
mod vm_name;
mod vm_storage;

pub use console::{ConsoleDialer, ConsoleLink};
pub use creation::{CreationStage, VmCreation};
pub use hypervisor::Hypervisor;
pub use plan::VmPlan;
pub use spec::{
    HOST_RESERVE_MIB, MAX_DISK_GIB, MIN_DISK_GIB, MIN_MEMORY_MIB, ReadyImage, VmNetwork, VmSource, VmSpec,
};
pub use support::{HostArch, HostFacts, VmProblem, VmSupport};
pub use vm::{PowerAction, Vm, VmState, check_delete, check_power};
pub use vm_name::VmName;
pub use vm_storage::{ProgressFn, VmStorage};
