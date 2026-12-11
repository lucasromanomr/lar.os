//! Whether this host can run virtual machines, and what is missing if not.

/// The host's processor family.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum HostArch {
    X86_64,
    Aarch64,
    /// Anything else, such as a 32-bit Raspberry Pi OS (`armv7l`).
    Other(String),
}

impl HostArch {
    /// From the name Rust or `uname -m` gives the architecture.
    pub fn from_name(name: &str) -> Self {
        match name {
            "x86_64" | "amd64" => Self::X86_64,
            "aarch64" | "arm64" => Self::Aarch64,
            other => Self::Other(other.to_owned()),
        }
    }

    /// The name shown to people and used in image file names.
    pub fn name(&self) -> &str {
        match self {
            Self::X86_64 => "x86_64",
            Self::Aarch64 => "aarch64",
            Self::Other(name) => name,
        }
    }
}

/// What the host has for running machines, as the adapter found it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HostFacts {
    pub arch: HostArch,
    /// `/dev/kvm` exists.
    pub kvm_device: bool,
    /// x86 only: the CPU advertises VT-x or AMD-V. `None` on other hosts.
    pub cpu_virt_flag: Option<bool>,
    /// The `virsh` command exists.
    pub virsh: bool,
    /// libvirt answers on `qemu:///system`.
    pub libvirt_running: bool,
    /// The QEMU emulator for this architecture and `qemu-img` exist.
    pub qemu: bool,
    /// UEFI firmware for guests (OVMF or AAVMF) exists.
    pub uefi_firmware: bool,
    pub cpus: u32,
    pub memory_mib: u64,
    /// The wired interface of the default route, for machines on the home
    /// network. `None` on Wi-Fi, where macvtap does not work.
    pub home_interface: Option<String>,
}

/// One reason the host cannot run machines yet, in the order to fix them.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum VmProblem {
    ArchUnsupported,
    NoHardwareVirtualization,
    VirtualizationOff,
    KvmMissing,
    LibvirtMissing,
    LibvirtStopped,
    QemuMissing,
    FirmwareMissing,
}

impl VmProblem {
    /// Stable code the UI words in the user's language.
    pub fn code(self) -> &'static str {
        match self {
            Self::ArchUnsupported => "vms_arch_unsupported",
            Self::NoHardwareVirtualization => "vms_no_hardware_virtualization",
            Self::VirtualizationOff => "vms_virtualization_off",
            Self::KvmMissing => "vms_kvm_missing",
            Self::LibvirtMissing => "vms_libvirt_missing",
            Self::LibvirtStopped => "vms_libvirt_stopped",
            Self::QemuMissing => "vms_qemu_missing",
            Self::FirmwareMissing => "vms_firmware_missing",
        }
    }
}

/// The verdict on a host: ready, or the list of what is missing.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VmSupport {
    pub arch: HostArch,
    pub problems: Vec<VmProblem>,
    pub cpus: u32,
    pub memory_mib: u64,
    pub home_interface: Option<String>,
}

impl VmSupport {
    /// Judges `facts`. A hardware problem hides the software ones below it
    /// only when software could not help; missing packages are always listed
    /// so the owner can install them in one go.
    pub fn assess(facts: &HostFacts) -> Self {
        let mut problems = Vec::new();
        match (&facts.arch, facts.cpu_virt_flag) {
            (HostArch::Other(_), _) => problems.push(VmProblem::ArchUnsupported),
            (HostArch::X86_64, Some(false)) => problems.push(VmProblem::NoHardwareVirtualization),
            _ if !facts.kvm_device => problems.push(match facts.arch {
                HostArch::X86_64 => VmProblem::VirtualizationOff,
                _ => VmProblem::KvmMissing,
            }),
            _ => {}
        }
        if problems.contains(&VmProblem::ArchUnsupported) {
            return Self::with(facts, problems);
        }
        if !facts.virsh {
            problems.push(VmProblem::LibvirtMissing);
        } else if !facts.libvirt_running {
            problems.push(VmProblem::LibvirtStopped);
        }
        if !facts.qemu {
            problems.push(VmProblem::QemuMissing);
        }
        if !facts.uefi_firmware {
            problems.push(VmProblem::FirmwareMissing);
        }
        Self::with(facts, problems)
    }

    fn with(facts: &HostFacts, problems: Vec<VmProblem>) -> Self {
        Self {
            arch: facts.arch.clone(),
            problems,
            cpus: facts.cpus,
            memory_mib: facts.memory_mib,
            home_interface: facts.home_interface.clone(),
        }
    }

    /// Nothing is missing: machines can be made and run.
    pub fn ready(&self) -> bool {
        self.problems.is_empty()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn pi5() -> HostFacts {
        HostFacts {
            arch: HostArch::Aarch64,
            kvm_device: true,
            cpu_virt_flag: None,
            virsh: true,
            libvirt_running: true,
            qemu: true,
            uefi_firmware: true,
            cpus: 4,
            memory_mib: 8192,
            home_interface: Some("eth0".into()),
        }
    }

    #[test]
    fn a_complete_host_is_ready() {
        assert!(VmSupport::assess(&pi5()).ready());
    }

    #[test]
    fn a_fresh_pi_lists_every_package_to_install() {
        let facts = HostFacts {
            virsh: false,
            libvirt_running: false,
            qemu: false,
            uefi_firmware: false,
            ..pi5()
        };
        assert_eq!(
            VmSupport::assess(&facts).problems,
            [
                VmProblem::LibvirtMissing,
                VmProblem::QemuMissing,
                VmProblem::FirmwareMissing
            ]
        );
    }

    #[test]
    fn x86_tells_missing_cpu_support_from_switched_off_firmware() {
        let pc = HostFacts {
            arch: HostArch::X86_64,
            cpu_virt_flag: Some(true),
            kvm_device: false,
            ..pi5()
        };
        assert_eq!(VmSupport::assess(&pc).problems, [VmProblem::VirtualizationOff]);
        let old = HostFacts {
            cpu_virt_flag: Some(false),
            ..pc
        };
        assert_eq!(
            VmSupport::assess(&old).problems,
            [VmProblem::NoHardwareVirtualization]
        );
    }

    #[test]
    fn arm_without_kvm_and_32_bit_hosts() {
        let no_kvm = HostFacts {
            kvm_device: false,
            ..pi5()
        };
        assert_eq!(VmSupport::assess(&no_kvm).problems, [VmProblem::KvmMissing]);
        let armv7 = HostFacts {
            arch: HostArch::from_name("armv7l"),
            virsh: false,
            ..pi5()
        };
        assert_eq!(VmSupport::assess(&armv7).problems, [VmProblem::ArchUnsupported]);
    }

    #[test]
    fn libvirt_installed_but_stopped() {
        let facts = HostFacts {
            libvirt_running: false,
            ..pi5()
        };
        assert_eq!(VmSupport::assess(&facts).problems, [VmProblem::LibvirtStopped]);
    }
}
