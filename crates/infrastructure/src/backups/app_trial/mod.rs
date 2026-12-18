//! Restore only SQLite files into a disposable Memos process. There is no
//! installed-app dependency, host staging directory or caller-provided command.

mod archive;
mod sandbox;

use std::time::Duration;

use lar_domain::backups::{MemosCopy, TrialFailure};
use tokio::time::timeout;

use super::restic_command::Restic;

pub(super) async fn run(restic: &Restic<'_>, copy: &MemosCopy<'_>) -> Result<(), TrialFailure> {
    let mut container = None;
    let trial = async {
        sandbox::preflight().await?;
        let files = archive::list(restic, copy).await?;
        let id = container.insert(sandbox::launch().await?);
        for file in files {
            let mut sink = sandbox::writer(id, file.target)?;
            let mut input = sink.stdin.take().ok_or(TrialFailure::Isolation)?;
            archive::dump(restic, copy, &file, &mut input).await?;
            drop(input);
            if !sink.wait().await.is_ok_and(|status| status.success()) {
                return Err(TrialFailure::Data);
            }
        }
        sandbox::probe(id).await
    };
    let result = timeout(Duration::from_secs(90), trial)
        .await
        .unwrap_or(Err(TrialFailure::Timeout));
    // Even after a timeout, make an immediate attempt to remove it. If the
    // daemon goes away or LarOS stops, the container's own watchdog takes over.
    if let Some(id) = container {
        timeout(Duration::from_secs(5), sandbox::remove(&id))
            .await
            .map_err(|_| TrialFailure::Timeout)??;
    }
    result
}
