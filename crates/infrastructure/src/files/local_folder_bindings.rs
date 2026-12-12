//! Match a Files item against the effective Compose binds, including added folders.

use std::path::{Path, PathBuf};
use std::sync::Arc;

use async_trait::async_trait;
use lar_domain::DomainError;
use lar_domain::apps::{AppFiles, AppRepository, ComposeFile};
use lar_domain::files::{FolderBindings, RelativePath};

use super::jail::Jail;

/// Uses the same real parent directory as rename, move and trash, even in a member view.
pub struct LocalFolderBindings {
    jail: Jail,
    apps: Arc<dyn AppRepository>,
    files: Arc<dyn AppFiles>,
    root: PathBuf,
}

impl std::fmt::Debug for LocalFolderBindings {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("LocalFolderBindings").finish_non_exhaustive()
    }
}

impl LocalFolderBindings {
    /// Construct at startup or while opening a member's view. Both roots must exist.
    pub fn open(
        view_root: &Path,
        files_root: &Path,
        apps: Arc<dyn AppRepository>,
        files: Arc<dyn AppFiles>,
    ) -> Result<Self, DomainError> {
        Ok(Self {
            jail: Jail::open(view_root)?,
            apps,
            files,
            root: std::fs::canonicalize(files_root).map_err(|e| DomainError::external("files root", e))?,
        })
    }
}

#[async_trait]
impl FolderBindings for LocalFolderBindings {
    async fn mounted_by(&self, path: &RelativePath) -> Result<Vec<String>, DomainError> {
        let location = self.jail.location(path).await?;
        let mut names = Vec::new();
        // Only inspect installed apps on Get Info or before relocating an item.
        // Read one file at a time so a large catalog does not consume a Pi's memory.
        for app in self.apps.list().await? {
            let Some(yaml) = self.files.read_compose(&app.id).await? else {
                continue;
            };
            let target = location.clone();
            let root = self.root.clone();
            let used = tokio::task::spawn_blocking(move || matches_mount(&yaml, &target, &root))
                .await
                .map_err(|e| DomainError::external("app folders", e))??;
            if used {
                names.push(app.name);
            }
        }
        Ok(names)
    }
}

fn matches_mount(yaml: &str, target: &Path, root: &Path) -> Result<bool, DomainError> {
    // Bind paths are literal in the rendered file, with '$' escaped for Compose.
    let file = ComposeFile::parse(yaml).map_err(|_| DomainError::Unavailable("cannot verify app mounts"))?;
    Ok(file.bind_sources().iter().any(|source| {
        let path = PathBuf::from(source.replace("$$", "$"));
        path.starts_with(target)
            || (path.starts_with(root)
                && std::fs::canonicalize(path).is_ok_and(|resolved| resolved.starts_with(target)))
    }))
}

#[cfg(test)]
#[path = "local_folder_bindings_tests.rs"]
mod tests;
