//! Pure readers of what `virsh` and `/proc` print.

use lar_domain::vms::{Vm, VmName, VmState};

/// Reads `virsh dominfo` (`Key:   value` lines). `None` when a field LarOS
/// needs is missing or the name does not follow LarOS's naming rule.
pub(super) fn dominfo(text: &str) -> Option<Vm> {
    let field = |key: &str| {
        text.lines().find_map(|line| {
            let (k, v) = line.split_once(':')?;
            (k.trim() == key).then(|| v.trim())
        })
    };
    let memory_kib: u64 = field("Max memory")?.split_whitespace().next()?.parse().ok()?;
    Some(Vm {
        name: VmName::parse(field("Name")?).ok()?,
        uuid: field("UUID")?.to_owned(),
        state: state(field("State")?),
        vcpus: field("CPU(s)")?.parse().ok()?,
        memory_mib: memory_kib / 1024,
        autostart: field("Autostart")? == "enable",
    })
}

/// libvirt's state words (`virsh domstate`, the `State:` line of `dominfo`).
pub(super) fn state(word: &str) -> VmState {
    match word.trim() {
        "running" | "idle" | "blocked" => VmState::Running,
        "paused" | "pmsuspended" => VmState::Paused,
        "shut off" => VmState::ShutOff,
        "crashed" => VmState::Crashed,
        _ => VmState::Busy,
    }
}

/// The file paths of the `disk` devices in `virsh domblklist --details`
/// (`Type Device Target Source` columns). CD-ROMs and empty drives are left out.
pub(super) fn disk_files(text: &str) -> Vec<String> {
    text.lines()
        .filter_map(|line| {
            let mut cols = line.split_whitespace();
            let (kind, device, _target) = (cols.next()?, cols.next()?, cols.next()?);
            let source = cols.collect::<Vec<_>>().join(" ");
            (kind == "file" && device == "disk" && source.starts_with('/')).then_some(source)
        })
        .collect()
}

/// Whether `/proc/cpuinfo` lists VT-x (`vmx`) or AMD-V (`svm`).
pub(super) fn cpu_virt_flag(cpuinfo: &str) -> bool {
    cpuinfo
        .lines()
        .filter(|l| l.starts_with("flags"))
        .any(|l| l.split_whitespace().any(|f| f == "vmx" || f == "svm"))
}

/// `MemTotal` of `/proc/meminfo`, in MiB.
pub(super) fn mem_total_mib(meminfo: &str) -> Option<u64> {
    let line = meminfo.lines().find(|l| l.starts_with("MemTotal:"))?;
    let kib: u64 = line.split_whitespace().nth(1)?.parse().ok()?;
    Some(kib / 1024)
}

/// The interface of the IPv4 default route in `/proc/net/route`.
pub(super) fn default_route_interface(route: &str) -> Option<String> {
    route.lines().skip(1).find_map(|line| {
        let mut cols = line.split_whitespace();
        let (iface, dest) = (cols.next()?, cols.next()?);
        (dest == "00000000").then(|| iface.to_owned())
    })
}

/// The TCP port of `virsh vncdisplay` (`:0`, `127.0.0.1:1`): VNC display N
/// listens on 5900 + N. `None` when the machine shows no VNC screen.
pub(super) fn vnc_port(text: &str) -> Option<u16> {
    let (_, display) = text.trim().rsplit_once(':')?;
    5900u16.checked_add(display.parse().ok()?)
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;

    const DOMINFO: &str = "Id:             -
Name:           haos
UUID:           5e1c9a6e-2f43-4d0b-9a55-0c4f4f9f2b11
OS Type:        hvm
State:          shut off
CPU(s):         2
Max memory:     4194304 KiB
Used memory:    4194304 KiB
Persistent:     yes
Autostart:      enable
Managed save:   no
";

    #[test]
    fn reads_dominfo() {
        let vm = dominfo(DOMINFO).unwrap();
        assert_eq!(vm.name.as_str(), "haos");
        assert_eq!(vm.state, VmState::ShutOff);
        assert_eq!((vm.vcpus, vm.memory_mib, vm.autostart), (2, 4096, true));
    }

    #[test]
    fn skips_names_outside_the_rule() {
        assert!(dominfo(&DOMINFO.replace("haos", "my vm")).is_none());
        assert!(dominfo("Name: x\n").is_none());
    }

    #[test]
    fn maps_states() {
        assert_eq!(state("in shutdown"), VmState::Busy);
        assert_eq!(state("paused"), VmState::Paused);
        assert_eq!(state("idle"), VmState::Running);
        assert_eq!(state("crashed\n"), VmState::Crashed);
    }

    #[test]
    fn keeps_only_file_disks() {
        let text = " Type   Device   Target   Source
-----------------------------------------------------------
 file   disk     vda      /var/lib/lar/vms/haos/disk 1.qcow2
 file   cdrom    sda      /DATA/isos/debian.iso
 file   cdrom    sdb      -
 block  disk     vdb      /dev/sdb
";
        assert_eq!(disk_files(text), ["/var/lib/lar/vms/haos/disk 1.qcow2"]);
    }

    #[test]
    fn finds_the_default_route() {
        let route = "Iface\tDestination\tGateway\n\
            docker0\t000011AC\t00000000\n\
            eth0\t00000000\t0108A8C0\n";
        assert_eq!(default_route_interface(route).as_deref(), Some("eth0"));
        assert_eq!(default_route_interface("Iface\tDestination\n"), None);
    }

    #[test]
    fn reads_cpu_flags_and_memory() {
        assert!(cpu_virt_flag("processor: 0\nflags\t\t: fpu vme svm sse\n"));
        assert!(!cpu_virt_flag("flags\t\t: fpu vme sse\nFeatures: vmx\n"));
        assert_eq!(mem_total_mib("MemTotal:        8245692 kB\n"), Some(8052));
    }

    #[test]
    fn reads_the_vnc_port() {
        assert_eq!(vnc_port(":0\n"), Some(5900));
        assert_eq!(vnc_port("127.0.0.1:3\n\n"), Some(5903));
        assert_eq!(vnc_port(""), None);
        assert_eq!(vnc_port(":x"), None);
        assert_eq!(vnc_port(":70000"), None);
    }
}
