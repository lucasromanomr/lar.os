//! Runs the adapter against a fake `virsh` script that records its arguments.

use std::os::unix::fs::PermissionsExt;

use std::path::PathBuf;

use lar_domain::vms::{HostArch, Hypervisor, PowerAction, VmName, VmNetwork, VmPlan, VmState};

use super::VirshHypervisor;

struct Fake {
    dir: tempfile::TempDir,
    hv: VirshHypervisor,
}

impl Fake {
    /// `state` is what `dominfo` and `domstate` answer for the one machine `haos`.
    fn new(state: &str) -> Self {
        let dir = tempfile::tempdir().unwrap();
        let d = dir.path();
        let vms = d.join("vms");
        std::fs::create_dir_all(vms.join("haos")).unwrap();
        std::fs::write(vms.join("haos/disk.qcow2"), "").unwrap();
        std::fs::write(d.join("other.qcow2"), "").unwrap();
        let script = format!(
            r#"#!/bin/sh
shift 2
echo "$@" >> "{d}/args"
case "$1" in
  version) echo "Using API: QEMU 9.0.0" ;;
  list) printf 'haos\nbad name\n\n' ;;
  domstate) echo "{state}" ;;
  dominfo) printf 'Name: haos\nUUID: u-1\nState: {state}\nCPU(s): 2\nMax memory: 2097152 KiB\nAutostart: disable\n' ;;
  vncdisplay) echo "127.0.0.1:2" ;;
  net-info) echo "Active:         no" ;;
  define) cp "$2" "{d}/defined.xml" ;;
  domblklist) printf ' file disk vda {d}/vms/haos/disk.qcow2\n file disk vdb {d}/other.qcow2\n file cdrom sda /x.iso\n' ;;
esac
"#,
            d = d.display()
        );
        let virsh = d.join("virsh");
        std::fs::write(&virsh, script).unwrap();
        std::fs::set_permissions(&virsh, std::fs::Permissions::from_mode(0o755)).unwrap();
        let hv = VirshHypervisor::with_paths(virsh, d.join("root"), vms);
        Self { dir, hv }
    }

    fn args(&self) -> Vec<String> {
        std::fs::read_to_string(self.dir.path().join("args"))
            .unwrap_or_default()
            .lines()
            .map(str::to_owned)
            .collect()
    }
}

fn haos() -> VmName {
    VmName::parse("haos").unwrap()
}

#[tokio::test]
async fn lists_machines_and_skips_odd_names() {
    let fake = Fake::new("running");
    let vms = fake.hv.list().await.unwrap();
    assert_eq!(vms.len(), 1);
    assert_eq!((vms[0].state, vms[0].memory_mib), (VmState::Running, 2048));
    assert_eq!(fake.args(), ["list --all --name", "dominfo haos"]);
}

#[tokio::test]
async fn facts_see_virsh_and_an_empty_host() {
    let fake = Fake::new("running");
    let facts = fake.hv.facts().await.unwrap();
    assert!(facts.virsh && facts.libvirt_running);
    assert!(!facts.kvm_device && !facts.qemu && !facts.uefi_firmware);
    let missing = VirshHypervisor::with_paths(
        fake.dir.path().join("nope"),
        fake.dir.path().into(),
        fake.dir.path().into(),
    );
    let facts = missing.facts().await.unwrap();
    assert!(!facts.virsh && !facts.libvirt_running);
}

#[tokio::test]
async fn start_resumes_a_paused_machine() {
    let fake = Fake::new("paused");
    fake.hv.power(&haos(), PowerAction::Start).await.unwrap();
    fake.hv.power(&haos(), PowerAction::ForceOff).await.unwrap();
    assert_eq!(fake.args(), ["domstate haos", "resume haos", "destroy haos"]);
    let fake = Fake::new("shut off");
    fake.hv.power(&haos(), PowerAction::Start).await.unwrap();
    assert_eq!(fake.args(), ["domstate haos", "start haos"]);
}

#[tokio::test]
async fn autostart_switch() {
    let fake = Fake::new("running");
    fake.hv.set_autostart(&haos(), true).await.unwrap();
    fake.hv.set_autostart(&haos(), false).await.unwrap();
    assert_eq!(fake.args(), ["autostart haos", "autostart --disable haos"]);
}

#[tokio::test]
async fn delete_removes_only_disks_in_the_vms_folder() {
    let fake = Fake::new("shut off");
    let d = fake.dir.path();
    fake.hv.delete(&haos(), false).await.unwrap();
    assert!(!d.join("vms/haos/disk.qcow2").exists());
    assert!(!d.join("vms/haos").exists());
    assert!(d.join("other.qcow2").exists());
    assert_eq!(
        fake.args(),
        [
            "domblklist --details haos",
            "undefine --nvram --managed-save haos"
        ]
    );
}

#[tokio::test]
async fn delete_can_keep_the_disks() {
    let fake = Fake::new("shut off");
    fake.hv.delete(&haos(), true).await.unwrap();
    assert!(fake.dir.path().join("vms/haos/disk.qcow2").exists());
    assert_eq!(fake.args(), ["undefine --nvram --managed-save haos"]);
}

#[tokio::test]
async fn create_starts_the_private_network_then_defines_and_boots() {
    let fake = Fake::new("shut off");
    let plan = VmPlan {
        name: haos(),
        arch: HostArch::Aarch64,
        vcpus: 2,
        memory_mib: 2048,
        disk: PathBuf::from("/vms/haos/disk.qcow2"),
        cdrom: None,
        network: VmNetwork::Private,
        home_interface: None,
    };
    fake.hv.create(&plan).await.unwrap();
    let args = fake.args();
    assert_eq!(args[..2], ["net-info default", "net-start default"]);
    assert!(args[2].starts_with("define "));
    assert_eq!(args[3], "start haos");
    let xml = std::fs::read_to_string(fake.dir.path().join("defined.xml")).unwrap();
    assert!(xml.contains("<name>haos</name>"));
}

#[tokio::test]
async fn reads_the_vnc_port() {
    let fake = Fake::new("running");
    assert_eq!(fake.hv.vnc_port(&haos()).await.unwrap(), Some(5902));
    assert_eq!(fake.args(), ["vncdisplay haos"]);
}
