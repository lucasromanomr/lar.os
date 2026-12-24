//! [`Hypervisor`] on libvirt's system connection, through `virsh`.

use std::path::{Path, PathBuf};
use std::time::Duration;

use async_trait::async_trait;
use lar_domain::DomainError;
use lar_domain::vms::{HostArch, HostFacts, Hypervisor, PowerAction, Vm, VmName, VmNetwork, VmPlan, VmState};

use super::{domain_xml, host_probe, parse};
use crate::command;

const LABEL: &str = "virsh";
const URI: &str = "qemu:///system";
/// Reading answers at once; a shutdown request returns before the guest is off.
const QUICK: Duration = Duration::from_secs(15);
/// `destroy` and `undefine` may wait for QEMU to exit.
const SLOW: Duration = Duration::from_secs(60);

/// libvirt through `virsh -c qemu:///system`.
#[derive(Debug, Clone)]
pub struct VirshHypervisor {
    virsh: PathBuf,
    /// Where the host's files are looked up (`/`; a temporary folder in tests).
    root: PathBuf,
    /// LarOS's own disk folder. Only disk files below it are ever deleted.
    vms_dir: PathBuf,
}

impl VirshHypervisor {
    /// The production adapter; `vms_dir` holds the disks LarOS makes.
    pub fn new(vms_dir: PathBuf) -> Self {
        Self::with_paths(PathBuf::from("virsh"), PathBuf::from("/"), vms_dir)
    }

    /// For tests: another `virsh` program and another host root.
    pub fn with_paths(virsh: PathBuf, root: PathBuf, vms_dir: PathBuf) -> Self {
        Self { virsh, root, vms_dir }
    }

    async fn virsh(&self, args: &[&str], limit: Duration) -> Result<String, DomainError> {
        let all = ["-c", URI].iter().chain(args);
        command::run(LABEL, &self.virsh, all, limit).await
    }

    /// Paths of the machine's disk files that live in LarOS's own folder.
    async fn own_disks(&self, name: &VmName) -> Result<Vec<PathBuf>, DomainError> {
        let text = self
            .virsh(&["domblklist", "--details", name.as_str()], QUICK)
            .await?;
        let base = canonical(&self.vms_dir).await;
        let mut own = Vec::new();
        for file in parse::disk_files(&text) {
            let path = canonical(Path::new(&file)).await;
            if base
                .as_ref()
                .zip(path.as_ref())
                .is_some_and(|(b, p)| p.starts_with(b))
            {
                own.extend(path);
            }
        }
        Ok(own)
    }
}

impl VirshHypervisor {
    /// libvirt's `default` NAT network, started when it is not running. Its
    /// DNS server can clash with an ad blocker on port 53, so it is started
    /// only when a machine asks for it, and never set to start at boot.
    async fn private_network(&self) -> Result<(), DomainError> {
        let info = self.virsh(&["net-info", "default"], QUICK).await;
        let active = info.as_deref().is_ok_and(|text| {
            text.lines()
                .any(|l| l.starts_with("Active:") && l.trim_end().ends_with("yes"))
        });
        if active {
            return Ok(());
        }
        self.virsh(&["net-start", "default"], QUICK)
            .await
            .map(drop)
            .map_err(|e| {
                tracing::warn!(error = %e, "libvirt's private network did not start");
                DomainError::unavailable_rule(
                    "vm_private_network_unavailable",
                    "libvirt's private network could not start",
                )
            })
    }
}

/// The real path, or `None` when it does not exist (so it can never match).
async fn canonical(path: &Path) -> Option<PathBuf> {
    tokio::fs::canonicalize(path).await.ok()
}

#[async_trait]
impl Hypervisor for VirshHypervisor {
    async fn facts(&self) -> Result<HostFacts, DomainError> {
        let arch = HostArch::from_name(std::env::consts::ARCH);
        let found = host_probe::installed(&self.root, &arch).await;
        let ran = command::output(LABEL, &self.virsh, ["-c", URI, "version"], QUICK).await;
        let (virsh, libvirt_running) = match ran {
            Ok(r) => (true, r.ok),
            Err(DomainError::Unavailable(_)) => (false, false),
            Err(e) => {
                tracing::warn!(error = %e, "virsh did not answer");
                (true, false)
            }
        };
        Ok(HostFacts {
            arch,
            kvm_device: found.kvm_device,
            cpu_virt_flag: found.cpu_virt_flag,
            virsh,
            libvirt_running,
            qemu: found.qemu,
            uefi_firmware: found.uefi_firmware,
            cpus: std::thread::available_parallelism().map_or(1, |n| n.get() as u32),
            memory_mib: found.memory_mib,
            home_interface: found.home_interface,
        })
    }

    async fn create(&self, plan: &VmPlan) -> Result<(), DomainError> {
        if plan.network == VmNetwork::Private {
            self.private_network().await?;
        }
        let xml = tempfile::Builder::new()
            .prefix("lar-vm-")
            .suffix(".xml")
            .tempfile()
            .map_err(|e| DomainError::external("vm definition", e))?;
        tokio::fs::write(xml.path(), domain_xml::domain_xml(plan))
            .await
            .map_err(|e| DomainError::external("vm definition", e))?;
        let file = xml.path().to_string_lossy().into_owned();
        self.virsh(&["define", &file], QUICK).await?;
        if let Err(e) = self.virsh(&["start", plan.name.as_str()], SLOW).await {
            // A machine that never booted is not left behind half made.
            let _ = self
                .virsh(&["undefine", "--nvram", plan.name.as_str()], SLOW)
                .await;
            return Err(e);
        }
        Ok(())
    }

    async fn list(&self) -> Result<Vec<Vm>, DomainError> {
        let names = self.virsh(&["list", "--all", "--name"], QUICK).await?;
        let mut vms = Vec::new();
        for name in names.lines().map(str::trim).filter(|n| !n.is_empty()) {
            let Ok(checked) = VmName::parse(name) else {
                tracing::warn!(name, "skipping a machine whose name LarOS cannot handle");
                continue;
            };
            let info = self.virsh(&["dominfo", checked.as_str()], QUICK).await?;
            match parse::dominfo(&info) {
                Some(vm) => vms.push(vm),
                None => tracing::warn!(name, "could not read the machine's details"),
            }
        }
        vms.sort_by(|a, b| a.name.as_str().cmp(b.name.as_str()));
        Ok(vms)
    }

    async fn power(&self, name: &VmName, action: PowerAction) -> Result<(), DomainError> {
        let n = name.as_str();
        match action {
            PowerAction::Start => {
                let now = parse::state(&self.virsh(&["domstate", n], QUICK).await?);
                let verb = if now == VmState::Paused { "resume" } else { "start" };
                self.virsh(&[verb, n], SLOW).await?
            }
            PowerAction::Shutdown => self.virsh(&["shutdown", n], QUICK).await?,
            PowerAction::ForceOff => self.virsh(&["destroy", n], SLOW).await?,
            PowerAction::Restart => self.virsh(&["reboot", n], QUICK).await?,
        };
        Ok(())
    }

    async fn vnc_port(&self, name: &VmName) -> Result<Option<u16>, DomainError> {
        Ok(parse::vnc_port(
            &self.virsh(&["vncdisplay", name.as_str()], QUICK).await?,
        ))
    }

    async fn set_autostart(&self, name: &VmName, on: bool) -> Result<(), DomainError> {
        let args: &[&str] = if on {
            &["autostart", name.as_str()]
        } else {
            &["autostart", "--disable", name.as_str()]
        };
        self.virsh(args, QUICK).await.map(drop)
    }

    async fn delete(&self, name: &VmName, keep_disks: bool) -> Result<(), DomainError> {
        // Read the disks before the definition that names them is gone.
        let disks = if keep_disks {
            Vec::new()
        } else {
            self.own_disks(name).await?
        };
        self.virsh(&["undefine", "--nvram", "--managed-save", name.as_str()], SLOW)
            .await?;
        for disk in disks {
            if let Err(e) = tokio::fs::remove_file(&disk).await {
                tracing::warn!(error = %e, disk = %disk.display(), "could not delete a disk");
            }
        }
        // The machine's own folder goes too once empty; a folder with files stays.
        let _ = tokio::fs::remove_dir(self.vms_dir.join(name.as_str())).await;
        Ok(())
    }
}
