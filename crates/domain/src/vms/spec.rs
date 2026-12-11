//! What the owner asks for when making a machine, and the rules it must meet.

use super::{VmName, VmSupport};
use crate::DomainError;
use crate::files::RelativePath;

/// A ready-made disk image LarOS knows how to fetch.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ReadyImage {
    /// Home Assistant OS, the generic arm64 or x86-64 (`ova`) build.
    HomeAssistant,
}

impl ReadyImage {
    /// The smallest disk the image works with, in GiB.
    pub fn min_disk_gib(self) -> u32 {
        match self {
            Self::HomeAssistant => 32,
        }
    }
}

/// What the machine boots from first.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum VmSource {
    /// An installer ISO in Files, on a CD drive next to an empty disk.
    Iso(RelativePath),
    /// A ready disk image, downloaded and grown to the asked size.
    Image(ReadyImage),
}

/// How the machine reaches the network.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum VmNetwork {
    /// Its own address from the home router, through the server's cable
    /// (macvtap). The server itself cannot reach the machine this way.
    Home,
    /// Behind the server on libvirt's private network (NAT).
    Private,
}

/// A machine to make.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VmSpec {
    pub name: VmName,
    pub vcpus: u32,
    pub memory_mib: u64,
    pub disk_gib: u32,
    pub source: VmSource,
    pub network: VmNetwork,
}

/// Smallest memory a machine gets, in MiB.
pub const MIN_MEMORY_MIB: u64 = 512;
/// Memory always left to the server and its apps, in MiB.
pub const HOST_RESERVE_MIB: u64 = 1024;
/// Largest disk LarOS makes, in GiB.
pub const MAX_DISK_GIB: u32 = 4096;
/// Smallest empty disk, in GiB.
pub const MIN_DISK_GIB: u32 = 4;

impl VmSpec {
    /// Checks the spec against the host and the names already used. Each
    /// broken rule has its own code, with the limits as params.
    pub fn check(&self, support: &VmSupport, taken: &[VmName]) -> Result<(), DomainError> {
        if taken.contains(&self.name) {
            return Err(
                DomainError::conflict("vm_name_taken", format!("{} already exists", self.name))
                    .with("name", &self.name),
            );
        }
        if self.vcpus == 0 || self.vcpus > support.cpus {
            return Err(
                DomainError::invalid("vm_cpus_out_of_range", "too many or too few cores")
                    .with("max", support.cpus),
            );
        }
        let max_memory = support
            .memory_mib
            .saturating_sub(HOST_RESERVE_MIB)
            .max(MIN_MEMORY_MIB);
        if !(MIN_MEMORY_MIB..=max_memory).contains(&self.memory_mib) {
            return Err(
                DomainError::invalid("vm_memory_out_of_range", "memory out of range")
                    .with("min", MIN_MEMORY_MIB)
                    .with("max", max_memory),
            );
        }
        let min_disk = match self.source {
            VmSource::Image(image) => image.min_disk_gib(),
            VmSource::Iso(_) => MIN_DISK_GIB,
        };
        if !(min_disk..=MAX_DISK_GIB).contains(&self.disk_gib) {
            return Err(
                DomainError::invalid("vm_disk_out_of_range", "disk size out of range")
                    .with("min", min_disk)
                    .with("max", MAX_DISK_GIB),
            );
        }
        if self.network == VmNetwork::Home && support.home_interface.is_none() {
            return Err(DomainError::conflict(
                "vm_home_network_unavailable",
                "the home network needs the server on a cable",
            ));
        }
        Ok(())
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::super::HostArch;
    use super::*;

    fn support() -> VmSupport {
        VmSupport {
            arch: HostArch::Aarch64,
            problems: vec![],
            cpus: 4,
            memory_mib: 8052,
            home_interface: Some("eth0".into()),
        }
    }

    fn spec() -> VmSpec {
        VmSpec {
            name: VmName::parse("haos").unwrap(),
            vcpus: 2,
            memory_mib: 4096,
            disk_gib: 32,
            source: VmSource::Image(ReadyImage::HomeAssistant),
            network: VmNetwork::Home,
        }
    }

    fn code(s: VmSpec, sup: &VmSupport) -> Option<&'static str> {
        s.check(sup, &[]).err().and_then(|e| e.code())
    }

    #[test]
    fn a_home_assistant_machine_fits_a_pi() {
        assert!(spec().check(&support(), &[]).is_ok());
    }

    #[test]
    fn limits_follow_the_host() {
        let s = support();
        assert_eq!(
            code(VmSpec { vcpus: 5, ..spec() }, &s),
            Some("vm_cpus_out_of_range")
        );
        assert_eq!(
            code(VmSpec { vcpus: 0, ..spec() }, &s),
            Some("vm_cpus_out_of_range")
        );
        assert_eq!(
            code(
                VmSpec {
                    memory_mib: 7600,
                    ..spec()
                },
                &s
            ),
            Some("vm_memory_out_of_range")
        );
        assert_eq!(
            code(
                VmSpec {
                    memory_mib: 256,
                    ..spec()
                },
                &s
            ),
            Some("vm_memory_out_of_range")
        );
    }

    #[test]
    fn disks_have_a_floor_per_source() {
        let s = support();
        assert_eq!(
            code(
                VmSpec {
                    disk_gib: 16,
                    ..spec()
                },
                &s
            ),
            Some("vm_disk_out_of_range")
        );
        let iso = VmSource::Iso(RelativePath::parse("isos/debian.iso").unwrap());
        assert!(
            VmSpec {
                disk_gib: 16,
                source: iso,
                ..spec()
            }
            .check(&s, &[])
            .is_ok()
        );
    }

    #[test]
    fn home_network_needs_a_cable_and_names_are_unique() {
        let wifi = VmSupport {
            home_interface: None,
            ..support()
        };
        assert_eq!(code(spec(), &wifi), Some("vm_home_network_unavailable"));
        assert!(
            VmSpec {
                network: VmNetwork::Private,
                ..spec()
            }
            .check(&wifi, &[])
            .is_ok()
        );
        let taken = [VmName::parse("haos").unwrap()];
        assert_eq!(
            spec().check(&support(), &taken).unwrap_err().code(),
            Some("vm_name_taken")
        );
    }
}
