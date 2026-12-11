use std::sync::Arc;

use lar_domain::DomainError;
use lar_domain::vms::{ConsoleDialer, ConsoleLink, Hypervisor, VmName, VmState};

use super::ready_machine;

/// Use case: connect to a running machine's screen.
#[derive(Clone)]
pub struct OpenVmConsole {
    hv: Arc<dyn Hypervisor>,
    dialer: Arc<dyn ConsoleDialer>,
}

impl std::fmt::Debug for OpenVmConsole {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("OpenVmConsole").finish_non_exhaustive()
    }
}

impl OpenVmConsole {
    pub fn new(hv: Arc<dyn Hypervisor>, dialer: Arc<dyn ConsoleDialer>) -> Self {
        Self { hv, dialer }
    }

    /// A machine that is off is `vm_not_running`; one without a screen is
    /// `vm_console_unavailable`.
    pub async fn execute(&self, name: &VmName) -> Result<Box<dyn ConsoleLink>, DomainError> {
        let vm = ready_machine(self.hv.as_ref(), name).await?;
        if !matches!(vm.state, VmState::Running | VmState::Paused) {
            return Err(
                DomainError::conflict("vm_not_running", format!("machine {name} is off")).with("name", name),
            );
        }
        let port = self.hv.vnc_port(name).await?.ok_or_else(|| {
            DomainError::unavailable_rule("vm_console_unavailable", "the machine has no screen")
                .with("name", name)
        })?;
        self.dialer.dial(port).await
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use std::sync::Mutex;

    use async_trait::async_trait;

    use super::super::fakes::FakeHypervisor;
    use super::*;

    #[derive(Default)]
    struct Dialer(Mutex<Vec<u16>>);

    struct Link;

    #[async_trait]
    impl ConsoleLink for Link {
        async fn read(&self) -> Option<Vec<u8>> {
            None
        }
        async fn write(&self, _: &[u8]) -> Result<(), DomainError> {
            Ok(())
        }
    }

    #[async_trait]
    impl ConsoleDialer for Dialer {
        async fn dial(&self, port: u16) -> Result<Box<dyn ConsoleLink>, DomainError> {
            self.0.lock().unwrap().push(port);
            Ok(Box::new(Link))
        }
    }

    fn name() -> VmName {
        VmName::parse("haos").unwrap()
    }

    #[tokio::test]
    async fn dials_the_running_machines_port() {
        let dialer = Arc::new(Dialer::default());
        let hv = Arc::new(FakeHypervisor::with_vm("haos", VmState::Running));
        assert!(
            OpenVmConsole::new(hv, dialer.clone())
                .execute(&name())
                .await
                .is_ok()
        );
        assert_eq!(*dialer.0.lock().unwrap(), [5900]);
    }

    #[tokio::test]
    async fn refuses_machines_that_are_off_or_have_no_screen() {
        let dialer = Arc::new(Dialer::default());
        let off = Arc::new(FakeHypervisor::with_vm("haos", VmState::ShutOff));
        let e = OpenVmConsole::new(off, dialer.clone())
            .execute(&name())
            .await
            .err()
            .unwrap();
        assert_eq!(e.code(), Some("vm_not_running"));
        let blind = FakeHypervisor::with_vm("haos", VmState::Running);
        *blind.vnc.lock().unwrap() = None;
        let e = OpenVmConsole::new(Arc::new(blind), dialer.clone())
            .execute(&name())
            .await
            .err()
            .unwrap();
        assert_eq!(e.code(), Some("vm_console_unavailable"));
        assert!(dialer.0.lock().unwrap().is_empty());
    }
}
