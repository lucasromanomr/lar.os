//! A machine ready to be defined: the spec with real paths filled in.

use std::path::PathBuf;

use super::VmName;
use super::{HostArch, VmNetwork};

/// Everything the hypervisor needs to define and boot a machine.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VmPlan {
    pub name: VmName,
    pub arch: HostArch,
    pub vcpus: u32,
    pub memory_mib: u64,
    /// The machine's own disk (qcow2).
    pub disk: PathBuf,
    /// An installer ISO on a CD drive, booted first.
    pub cdrom: Option<PathBuf>,
    pub network: VmNetwork,
    /// The wired interface for [`VmNetwork::Home`].
    pub home_interface: Option<String>,
}
