//! Port to the hypervisor (libvirt with QEMU/KVM).

use async_trait::async_trait;

use super::{HostFacts, PowerAction, Vm, VmName, VmPlan};
use crate::DomainError;

/// Port: the machine's hypervisor and the virtual machines it runs.
#[async_trait]
pub trait Hypervisor: Send + Sync {
    /// What the host has for running machines. Never fails for a missing
    /// piece: that is a `false` in the facts.
    async fn facts(&self) -> Result<HostFacts, DomainError>;
    /// Every machine the hypervisor knows, sorted by name.
    async fn list(&self) -> Result<Vec<Vm>, DomainError>;
    /// Defines the machine from `plan` and boots it. A machine whose network
    /// cannot start (no private network) is left undefined.
    async fn create(&self, plan: &VmPlan) -> Result<(), DomainError>;
    /// Applies a power action. The caller has checked it fits the state.
    async fn power(&self, name: &VmName, action: PowerAction) -> Result<(), DomainError>;
    /// The loopback port of the machine's VNC screen, or `None` when it has
    /// none (it is off, or was made without graphics).
    async fn vnc_port(&self, name: &VmName) -> Result<Option<u16>, DomainError>;
    /// Makes the machine start (or not) when the server starts.
    async fn set_autostart(&self, name: &VmName, on: bool) -> Result<(), DomainError>;
    /// Removes a stopped machine. Unless `keep_disks`, also deletes the disk
    /// files LarOS made for it; files elsewhere are never touched.
    async fn delete(&self, name: &VmName, keep_disks: bool) -> Result<(), DomainError>;
}
