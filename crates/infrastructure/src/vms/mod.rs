//! Adapter of the virtual machines feature: libvirt with QEMU/KVM through the
//! `virsh` command, and the host facts read from `/dev`, `/proc` and the
//! usual package paths.

mod command;
mod host_probe;
mod parse;
mod virsh_hypervisor;
#[cfg(test)]
mod virsh_hypervisor_tests;

pub use virsh_hypervisor::VirshHypervisor;
