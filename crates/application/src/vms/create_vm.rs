use std::path::PathBuf;
use std::sync::Arc;

use lar_domain::DomainError;
use lar_domain::apps::TaskRunner;
use lar_domain::vms::{CreationStage, Hypervisor, VmPlan, VmSource, VmSpec, VmStorage, VmSupport};

use super::{CreationBoard, require_ready};

/// Use case: check a new machine, then make it in the background (disk or
/// image, definition, first boot) while the list shows how far it got.
#[derive(Clone)]
pub struct CreateVm {
    hv: Arc<dyn Hypervisor>,
    storage: Arc<dyn VmStorage>,
    board: Arc<CreationBoard>,
    runner: Arc<dyn TaskRunner>,
}

impl std::fmt::Debug for CreateVm {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("CreateVm").finish_non_exhaustive()
    }
}

impl CreateVm {
    pub fn new(
        hv: Arc<dyn Hypervisor>,
        storage: Arc<dyn VmStorage>,
        board: Arc<CreationBoard>,
        runner: Arc<dyn TaskRunner>,
    ) -> Self {
        Self {
            hv,
            storage,
            board,
            runner,
        }
    }

    /// Answers once the request is checked and the work started. Rule errors
    /// (size, name, network, a missing ISO) come back here, not in the list.
    pub async fn execute(&self, spec: VmSpec) -> Result<(), DomainError> {
        let support = VmSupport::assess(&self.hv.facts().await?);
        require_ready(&support)?;
        let mut taken: Vec<_> = self.hv.list().await?.into_iter().map(|vm| vm.name).collect();
        taken.extend(self.board.list().into_iter().map(|c| c.name));
        spec.check(&support, &taken)?;
        let cdrom = match &spec.source {
            VmSource::Iso(path) => Some(self.storage.iso(path).await?),
            VmSource::Image(_) => None,
        };
        let first = match spec.source {
            VmSource::Iso(_) => CreationStage::PreparingDisk,
            VmSource::Image(_) => CreationStage::Downloading { percent: None },
        };
        if !self.board.begin(&spec.name, first) {
            return Err(DomainError::conflict("vm_name_taken", "already being made").with("name", &spec.name));
        }
        let this = self.clone();
        self.runner
            .spawn(Box::pin(async move { this.run(spec, support, cdrom).await }));
        Ok(())
    }

    async fn run(&self, spec: VmSpec, support: VmSupport, cdrom: Option<PathBuf>) {
        let name = spec.name.clone();
        match self.make(&spec, &support, cdrom).await {
            Ok(()) => self.board.finish(&name),
            Err(e) => {
                tracing::warn!(error = %e, vm = %name, "could not make the virtual machine");
                self.storage.discard(&name).await;
                let code = e.code().unwrap_or("vm_create_failed");
                self.board.set(&name, CreationStage::Failed { code });
            }
        }
    }

    async fn make(
        &self,
        spec: &VmSpec,
        support: &VmSupport,
        cdrom: Option<PathBuf>,
    ) -> Result<(), DomainError> {
        let name = &spec.name;
        let board = &self.board;
        let disk = match spec.source {
            VmSource::Iso(_) => self.storage.blank_disk(name, spec.disk_gib).await?,
            VmSource::Image(image) => {
                let progress = |percent| board.set(name, CreationStage::Downloading { percent });
                let unpacking = || board.set(name, CreationStage::Unpacking);
                self.storage
                    .image_disk(name, image, &support.arch, spec.disk_gib, &progress, &unpacking)
                    .await?
            }
        };
        board.set(name, CreationStage::Starting);
        self.hv
            .create(&VmPlan {
                name: name.clone(),
                arch: support.arch.clone(),
                vcpus: spec.vcpus,
                memory_mib: spec.memory_mib,
                disk,
                cdrom,
                network: spec.network,
                home_interface: support.home_interface.clone(),
            })
            .await
    }
}
