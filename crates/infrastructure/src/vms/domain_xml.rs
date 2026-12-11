//! The libvirt domain XML for a [`VmPlan`]. Pure, so the shape is tested
//! without libvirt.

use std::path::Path;

use lar_domain::vms::{HostArch, VmNetwork, VmPlan};

/// Escapes text for an XML attribute or element.
fn esc(text: &str) -> String {
    text.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
        .replace('\'', "&apos;")
}

fn path(p: &Path) -> String {
    esc(&p.to_string_lossy())
}

/// A KVM machine with UEFI (Secure Boot off: Home Assistant OS refuses it),
/// a virtio disk, an optional CD drive booted first, VNC on loopback only
/// (the console goes through LarOS) and the chosen network.
pub(super) fn domain_xml(plan: &VmPlan) -> String {
    let (arch, machine, features, cd_bus) = match plan.arch {
        HostArch::Aarch64 => ("aarch64", "virt", "<acpi/><gic version='host'/>", "scsi"),
        _ => ("x86_64", "q35", "<acpi/><apic/>", "sata"),
    };
    let cdrom = plan.cdrom.as_deref().map_or_else(String::new, |iso| {
        format!(
            "<disk type='file' device='cdrom'><driver name='qemu' type='raw'/>\
             <source file='{}'/><target dev='sda' bus='{cd_bus}'/><readonly/><boot order='1'/></disk>",
            path(iso)
        )
    });
    let interface = match (plan.network, &plan.home_interface) {
        (VmNetwork::Home, Some(dev)) => format!(
            "<interface type='direct'><source dev='{}' mode='bridge'/><model type='virtio'/></interface>",
            esc(dev)
        ),
        _ => "<interface type='network'><source network='default'/><model type='virtio'/></interface>"
            .to_owned(),
    };
    format!(
        "<domain type='kvm'>\
<name>{name}</name>\
<memory unit='MiB'>{memory}</memory>\
<vcpu>{vcpus}</vcpu>\
<os firmware='efi'><type arch='{arch}' machine='{machine}'>hvm</type>\
<firmware><feature enabled='no' name='secure-boot'/><feature enabled='no' name='enrolled-keys'/></firmware></os>\
<features>{features}</features>\
<cpu mode='host-passthrough'/>\
<clock offset='utc'/>\
<on_poweroff>destroy</on_poweroff><on_reboot>restart</on_reboot><on_crash>destroy</on_crash>\
<devices>\
<disk type='file' device='disk'><driver name='qemu' type='qcow2' discard='unmap'/>\
<source file='{disk}'/><target dev='vda' bus='virtio'/><boot order='2'/></disk>\
{cdrom}\
<controller type='scsi' model='virtio-scsi'/>\
<controller type='usb' model='qemu-xhci'/>\
{interface}\
<graphics type='vnc' port='-1' autoport='yes' listen='127.0.0.1'/>\
<video><model type='virtio'/></video>\
<input type='tablet' bus='usb'/><input type='keyboard' bus='usb'/>\
<channel type='unix'><target type='virtio' name='org.qemu.guest_agent.0'/></channel>\
<rng model='virtio'><backend model='random'>/dev/urandom</backend></rng>\
</devices></domain>",
        name = esc(plan.name.as_str()),
        memory = plan.memory_mib,
        vcpus = plan.vcpus,
        disk = path(&plan.disk),
    )
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use std::path::PathBuf;

    use lar_domain::vms::VmName;

    use super::*;

    fn plan() -> VmPlan {
        VmPlan {
            name: VmName::parse("haos").unwrap(),
            arch: HostArch::Aarch64,
            vcpus: 2,
            memory_mib: 4096,
            disk: PathBuf::from("/var/lib/libvirt/images/lar/haos/disk.qcow2"),
            cdrom: None,
            network: VmNetwork::Home,
            home_interface: Some("eth0".into()),
        }
    }

    #[test]
    fn arm_home_network_without_cd() {
        let xml = domain_xml(&plan());
        assert!(xml.contains("<type arch='aarch64' machine='virt'>hvm</type>"));
        assert!(xml.contains("<feature enabled='no' name='secure-boot'/>"));
        assert!(xml.contains("<source dev='eth0' mode='bridge'/>"));
        assert!(xml.contains("listen='127.0.0.1'"));
        assert!(!xml.contains("cdrom"));
    }

    #[test]
    fn pc_with_an_iso_on_the_private_network() {
        let xml = domain_xml(&VmPlan {
            arch: HostArch::X86_64,
            cdrom: Some(PathBuf::from("/DATA/isos/Tom & Jerry's.iso")),
            network: VmNetwork::Private,
            ..plan()
        });
        assert!(xml.contains("machine='q35'"));
        assert!(xml.contains(
            "<source file='/DATA/isos/Tom &amp; Jerry&apos;s.iso'/><target dev='sda' bus='sata'/>"
        ));
        assert!(xml.contains("<source network='default'/>"));
    }
}
