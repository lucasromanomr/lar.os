//! Adapter of the virtual machines feature: libvirt with QEMU/KVM through the
//! `virsh` command, and the host facts read from `/dev`, `/proc` and the
//! usual package paths.

mod command;
mod domain_xml;
mod host_probe;
mod http;
mod local_vm_storage;
#[cfg(test)]
mod local_vm_storage_tests;
mod parse;
mod ready_images;
mod tcp_console_dialer;
mod virsh_hypervisor;
#[cfg(test)]
mod virsh_hypervisor_tests;

pub use local_vm_storage::LocalVmStorage;
pub use tcp_console_dialer::TcpConsoleDialer;
pub use virsh_hypervisor::VirshHypervisor;
