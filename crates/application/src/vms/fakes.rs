//! A hypervisor in memory for the use case tests.

use std::sync::Mutex;

use async_trait::async_trait;
use lar_domain::DomainError;
use lar_domain::vms::{HostArch, HostFacts, Hypervisor, PowerAction, Vm, VmName, VmPlan, VmState};

/// Answers fixed facts and machines and records every change asked of it.
pub(super) struct FakeHypervisor {
    pub facts: Mutex<HostFacts>,
    pub vms: Mutex<Vec<Vm>>,
    pub calls: Mutex<Vec<String>>,
    pub vnc: Mutex<Option<u16>>,
}

impl FakeHypervisor {
    /// A ready Raspberry Pi 5 with one machine.
    pub fn with_vm(name: &str, state: VmState) -> Self {
        Self {
            facts: Mutex::new(HostFacts {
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
            }),
            vms: Mutex::new(vec![Vm {
                name: VmName::parse(name).expect("valid test name"),
                uuid: "00000000-0000-0000-0000-000000000001".into(),
                state,
                vcpus: 2,
                memory_mib: 2048,
                autostart: true,
            }]),
            calls: Mutex::new(Vec::new()),
            vnc: Mutex::new(Some(5900)),
        }
    }

    fn record(&self, call: String) {
        self.calls.lock().expect("calls lock").push(call);
    }
}

#[async_trait]
impl Hypervisor for FakeHypervisor {
    async fn facts(&self) -> Result<HostFacts, DomainError> {
        Ok(self.facts.lock().expect("facts lock").clone())
    }

    async fn list(&self) -> Result<Vec<Vm>, DomainError> {
        Ok(self.vms.lock().expect("vms lock").clone())
    }

    async fn create(&self, plan: &VmPlan) -> Result<(), DomainError> {
        self.record(format!(
            "create {} {:?} cdrom={}",
            plan.name,
            plan.network,
            plan.cdrom.is_some()
        ));
        Ok(())
    }

    async fn power(&self, name: &VmName, action: PowerAction) -> Result<(), DomainError> {
        self.record(format!("power {name} {action:?}"));
        Ok(())
    }

    async fn vnc_port(&self, _: &VmName) -> Result<Option<u16>, DomainError> {
        Ok(*self.vnc.lock().expect("vnc lock"))
    }

    async fn set_autostart(&self, name: &VmName, on: bool) -> Result<(), DomainError> {
        self.record(format!("autostart {name} {on}"));
        Ok(())
    }

    async fn delete(&self, name: &VmName, keep_disks: bool) -> Result<(), DomainError> {
        self.record(format!("delete {name} keep={keep_disks}"));
        Ok(())
    }
}
