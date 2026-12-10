use lar_domain::DomainError;
use lar_domain::imports::ImportJobId;

use super::ImportDeps;

/// Use case: ask a queued or running job to stop.
#[derive(Debug, Clone)]
pub struct CancelImport {
    deps: ImportDeps,
}

impl CancelImport {
    /// Wires the use case to its ports.
    pub fn new(deps: ImportDeps) -> Self {
        Self { deps }
    }

    /// A running job stops after the current chunk (its partial file is
    /// removed); a queued one is marked cancelled when its turn comes.
    /// `Conflict` for a finished job, `NotFound` for an unknown one.
    pub async fn execute(&self, id: ImportJobId) -> Result<(), DomainError> {
        if self.deps.cancels.cancel(id) {
            return Ok(());
        }
        match self.deps.store.get(id).await? {
            Some(_) => Err(DomainError::Conflict("this import has already finished".into())),
            None => Err(DomainError::NotFound("import".into())),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::imports::fakes::{Fx, request};
    use crate::imports::{RunImport, SubmitImport};

    #[tokio::test]
    async fn queued_running_finished_and_unknown() {
        let fx = Fx::default();
        let job = SubmitImport::new(fx.deps()).execute(request()).await.unwrap();
        let cancel = CancelImport::new(fx.deps());
        cancel.execute(job.id).await.unwrap();
        RunImport::new(fx.deps()).execute(job.id).await;
        assert!(matches!(
            cancel.execute(job.id).await,
            Err(DomainError::Conflict(_))
        ));
        assert!(matches!(cancel.execute(99).await, Err(DomainError::NotFound(_))));
    }
}
