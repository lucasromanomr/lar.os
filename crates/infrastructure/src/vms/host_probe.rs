//! Facts about the host that need no `virsh`: devices, CPU flags, packages.

use std::path::Path;

use lar_domain::vms::HostArch;

use super::parse;

/// Emulators looked for, by architecture, under `/usr/bin` and `/usr/local/bin`.
fn emulator(arch: &HostArch) -> Option<&'static str> {
    match arch {
        HostArch::X86_64 => Some("qemu-system-x86_64"),
        HostArch::Aarch64 => Some("qemu-system-aarch64"),
        HostArch::Other(_) => None,
    }
}

/// UEFI firmware files of the Debian, Ubuntu and Fedora packages (`ovmf`,
/// `qemu-efi-aarch64`, `edk2-*`).
fn firmware(arch: &HostArch) -> &'static [&'static str] {
    match arch {
        HostArch::X86_64 => &[
            "usr/share/OVMF/OVMF_CODE_4M.fd",
            "usr/share/OVMF/OVMF_CODE.fd",
            "usr/share/edk2/ovmf/OVMF_CODE.fd",
            "usr/share/qemu/OVMF.fd",
        ],
        HostArch::Aarch64 => &[
            "usr/share/AAVMF/AAVMF_CODE.fd",
            "usr/share/qemu-efi-aarch64/QEMU_EFI.fd",
            "usr/share/edk2/aarch64/QEMU_EFI.fd",
        ],
        HostArch::Other(_) => &[],
    }
}

/// What is installed for `arch` below `root` (`/` in production).
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub(super) struct Installed {
    pub kvm_device: bool,
    pub cpu_virt_flag: Option<bool>,
    pub qemu: bool,
    pub uefi_firmware: bool,
    pub memory_mib: u64,
    /// The default route's interface, when it is wired (not Wi-Fi).
    pub home_interface: Option<String>,
}

/// Looks at files only; missing files are `false`, never an error.
pub(super) async fn installed(root: &Path, arch: &HostArch) -> Installed {
    let exists = |rel: &str| {
        let path = root.join(rel);
        async move { tokio::fs::try_exists(path).await.unwrap_or(false) }
    };
    let read = |rel: &str| {
        let path = root.join(rel);
        async move { tokio::fs::read_to_string(path).await.unwrap_or_default() }
    };
    let mut qemu = exists("usr/bin/qemu-img").await || exists("usr/local/bin/qemu-img").await;
    if let Some(bin) = emulator(arch) {
        qemu = qemu
            && (exists(&format!("usr/bin/{bin}")).await || exists(&format!("usr/local/bin/{bin}")).await);
    }
    let mut uefi_firmware = false;
    for path in firmware(arch) {
        uefi_firmware = uefi_firmware || exists(path).await;
    }
    let cpu_virt_flag = match arch {
        HostArch::X86_64 => Some(parse::cpu_virt_flag(&read("proc/cpuinfo").await)),
        _ => None,
    };
    let home_interface = match parse::default_route_interface(&read("proc/net/route").await) {
        Some(iface) if !exists(&format!("sys/class/net/{iface}/wireless")).await => Some(iface),
        _ => None,
    };
    Installed {
        home_interface,
        kvm_device: exists("dev/kvm").await,
        cpu_virt_flag,
        qemu: qemu && emulator(arch).is_some(),
        uefi_firmware,
        memory_mib: parse::mem_total_mib(&read("proc/meminfo").await).unwrap_or(0),
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;

    fn touch(root: &Path, rel: &str, text: &str) {
        let path = root.join(rel);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, text).unwrap();
    }

    #[tokio::test]
    async fn an_empty_host_has_nothing() {
        let dir = tempfile::tempdir().unwrap();
        let found = installed(dir.path(), &HostArch::X86_64).await;
        assert_eq!(found.cpu_virt_flag, Some(false));
        assert!(!found.kvm_device && !found.qemu && !found.uefi_firmware);
        assert_eq!(found.home_interface, None);
    }

    #[tokio::test]
    async fn wifi_is_no_home_interface() {
        let dir = tempfile::tempdir().unwrap();
        touch(
            dir.path(),
            "proc/net/route",
            "Iface Destination\nwlan0 00000000\n",
        );
        touch(dir.path(), "sys/class/net/wlan0/wireless/x", "");
        assert_eq!(
            installed(dir.path(), &HostArch::Aarch64).await.home_interface,
            None
        );
    }

    #[tokio::test]
    async fn a_ready_pi() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path();
        for rel in [
            "dev/kvm",
            "usr/bin/qemu-img",
            "usr/bin/qemu-system-aarch64",
            "usr/share/AAVMF/AAVMF_CODE.fd",
        ] {
            touch(root, rel, "");
        }
        touch(root, "proc/meminfo", "MemTotal:        8245692 kB\n");
        touch(root, "proc/net/route", "Iface Destination\neth0 00000000\n");
        let found = installed(root, &HostArch::Aarch64).await;
        assert_eq!(
            found,
            Installed {
                kvm_device: true,
                cpu_virt_flag: None,
                qemu: true,
                uefi_firmware: true,
                memory_mib: 8052,
                home_interface: Some("eth0".into()),
            }
        );
        // The x86 emulator is not there.
        assert!(!installed(root, &HostArch::X86_64).await.qemu);
    }
}
