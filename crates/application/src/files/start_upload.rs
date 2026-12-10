//! Opens a resumable upload after checking that the file may be written there.

use std::sync::Arc;

use lar_domain::DomainError;
use lar_domain::files::{EntryKind, FileStore, UploadSession, UploadSessions, UploadTarget};

/// Use case: start a resumable upload.
#[derive(Clone)]
pub struct StartUpload {
    store: Arc<dyn FileStore>,
    sessions: Arc<dyn UploadSessions>,
}

impl std::fmt::Debug for StartUpload {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("StartUpload").finish_non_exhaustive()
    }
}

impl StartUpload {
    pub fn new(store: Arc<dyn FileStore>, sessions: Arc<dyn UploadSessions>) -> Self {
        Self { store, sessions }
    }

    /// Refuses up front a name that is taken (unless `overwrite`) or is a folder, so the client
    /// learns it before sending gigabytes; the final move checks again.
    pub async fn execute(&self, target: UploadTarget) -> Result<UploadSession, DomainError> {
        let taken = self
            .store
            .list(&target.dir)
            .await?
            .into_iter()
            .find(|e| e.name == target.name.as_str());
        let path = target.dir.child(&target.name);
        match taken {
            Some(e) if e.kind == EntryKind::Dir => {
                return Err(DomainError::Conflict(format!("{path} is a folder")));
            }
            Some(_) if !target.overwrite => {
                return Err(DomainError::Conflict(format!("{path} already exists")));
            }
            _ => {}
        }
        self.sessions.create(target).await
    }
}

#[cfg(test)]
mod tests {
    use lar_domain::files::{FileName, RelativePath};

    use super::super::fake::{Fake, FakeSessions, entry};
    use super::*;

    fn target(name: &str, overwrite: bool) -> UploadTarget {
        UploadTarget {
            dir: RelativePath::parse("docs").unwrap(),
            name: FileName::parse(name).unwrap(),
            size: 10,
            overwrite,
        }
    }

    #[tokio::test]
    async fn refuses_taken_names_unless_replacing() {
        let store = Arc::new(Fake {
            listing: vec![
                entry("docs/a.txt", EntryKind::File),
                entry("docs/Dir", EntryKind::Dir),
            ],
            ..Fake::default()
        });
        let start = StartUpload::new(store, Arc::new(FakeSessions::default()));
        assert!(matches!(
            start.execute(target("a.txt", false)).await,
            Err(DomainError::Conflict(_))
        ));
        assert!(matches!(
            start.execute(target("Dir", true)).await,
            Err(DomainError::Conflict(_))
        ));
        assert_eq!(start.execute(target("a.txt", true)).await.unwrap().received, 0);
        assert!(start.execute(target("new.txt", false)).await.is_ok());
    }
}
