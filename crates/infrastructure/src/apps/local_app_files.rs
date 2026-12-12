use std::path::{Path, PathBuf};
use std::sync::Arc;

use async_trait::async_trait;
use lar_domain::DomainError;
use lar_domain::apps::{AppFiles, AppId, DataFolder, OwnershipReport};
use lar_domain::files::{RelativePath, Trash};

const COMPOSE: &str = "docker-compose.yml";
const PREVIOUS: &str = "docker-compose.prev.yml";
const BASE: &str = "docker-compose.base.yml";
const ORIGINAL: &str = "docker-compose.original.yml";
/// Digest of the compose file the user accepted, one line of hex.
const APPROVAL: &str = "approval.sha256";
const APP_DATA: &str = "AppData";
/// Owner of the entries a repair hands over: root, which Docker and older
/// LarOS versions created data folders as.
const ROOT: (u32, u32) = (0, 0);

/// App files on the local disk: `<apps_dir>/<id>/docker-compose.yml` (plus the
/// previous version) and data in `<files_root>/AppData/<id>`. Ids are checked
/// `[a-z0-9-]`, so every path stays inside those folders.
///
/// With [`LocalAppFiles::with_trash`], "delete data" moves the folder to the
/// Files trash, so a mistaken uninstall can be undone from there.
#[derive(Clone)]
pub struct LocalAppFiles {
    apps_dir: PathBuf,
    files_root: PathBuf,
    trash: Option<Arc<dyn Trash>>,
}

impl std::fmt::Debug for LocalAppFiles {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("LocalAppFiles")
            .field("apps_dir", &self.apps_dir)
            .field("files_root", &self.files_root)
            .field("trash", &self.trash.is_some())
            .finish()
    }
}

impl LocalAppFiles {
    pub fn new(apps_dir: &Path, files_root: &Path) -> Result<Self, DomainError> {
        let absolute = |p: &Path| std::path::absolute(p).map_err(|e| DomainError::external("apps folder", e));
        Ok(Self {
            apps_dir: absolute(apps_dir)?,
            files_root: absolute(files_root)?,
            trash: None,
        })
    }

    /// Moves deleted data folders to `trash` instead of deleting them.
    pub fn with_trash(self, trash: Arc<dyn Trash>) -> Self {
        Self {
            trash: Some(trash),
            ..self
        }
    }

    fn dir(&self, id: &AppId) -> PathBuf {
        self.apps_dir.join(id.as_str())
    }

    fn data(&self, id: &AppId) -> PathBuf {
        self.files_root.join(APP_DATA).join(id.as_str())
    }
}

fn io(e: std::io::Error) -> DomainError {
    DomainError::external("apps folder", e)
}

pub(super) async fn read_optional(path: &Path) -> Result<Option<String>, DomainError> {
    match tokio::fs::read_to_string(path).await {
        Ok(text) => Ok(Some(text)),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(None),
        Err(e) => Err(io(e)),
    }
}

/// Writes `name` in `dir` through a temporary file, so a crash never leaves half a file.
pub(super) async fn write_atomic(dir: &Path, name: &str, text: &str) -> Result<PathBuf, DomainError> {
    tokio::fs::create_dir_all(dir).await.map_err(io)?;
    let (file, temp) = (dir.join(name), dir.join(format!("{name}.tmp")));
    tokio::fs::write(&temp, text).await.map_err(io)?;
    tokio::fs::rename(&temp, &file).await.map_err(io)?;
    Ok(file)
}

async fn remove_dir(path: &Path) -> Result<(), DomainError> {
    match tokio::fs::remove_dir_all(path).await {
        Err(e) if e.kind() != std::io::ErrorKind::NotFound => Err(io(e)),
        _ => Ok(()),
    }
}

#[async_trait]
impl AppFiles for LocalAppFiles {
    async fn verify_library(&self, folder: &RelativePath) -> Result<(), DomainError> {
        use lar_domain::apps::{AppLibrary, library_error};

        AppLibrary::check_folder(folder)?;
        let path = self.files_root.join(folder.as_str());
        let real = tokio::fs::canonicalize(&path)
            .await
            .map_err(|_| library_error())?;
        if real != path
            || !tokio::fs::metadata(&real)
                .await
                .map_err(|_| library_error())?
                .is_dir()
        {
            return Err(library_error());
        }
        Ok(())
    }

    async fn write_compose(&self, id: &AppId, yaml: &str) -> Result<PathBuf, DomainError> {
        write_atomic(&self.dir(id), COMPOSE, yaml).await
    }

    async fn write_base(&self, id: &AppId, yaml: &str) -> Result<(), DomainError> {
        write_atomic(&self.dir(id), BASE, yaml).await.map(drop)
    }

    async fn read_base(&self, id: &AppId) -> Result<Option<String>, DomainError> {
        read_optional(&self.dir(id).join(BASE)).await
    }

    async fn read_approval(&self, id: &AppId) -> Result<Option<String>, DomainError> {
        read_optional(&self.dir(id).join(APPROVAL)).await
    }

    async fn write_approval(&self, id: &AppId, digest: &str) -> Result<(), DomainError> {
        write_atomic(&self.dir(id), APPROVAL, &format!("{digest}\n"))
            .await
            .map(drop)
    }

    async fn read_original(&self, id: &AppId) -> Result<Option<String>, DomainError> {
        read_optional(&self.dir(id).join(ORIGINAL)).await
    }

    async fn write_original(&self, id: &AppId, yaml: Option<&str>) -> Result<(), DomainError> {
        match yaml {
            Some(yaml) => write_atomic(&self.dir(id), ORIGINAL, yaml).await.map(drop),
            None => match tokio::fs::remove_file(self.dir(id).join(ORIGINAL)).await {
                Err(e) if e.kind() != std::io::ErrorKind::NotFound => Err(io(e)),
                _ => Ok(()),
            },
        }
    }

    async fn read_compose(&self, id: &AppId) -> Result<Option<String>, DomainError> {
        read_optional(&self.dir(id).join(COMPOSE)).await
    }

    fn compose_path(&self, id: &AppId) -> PathBuf {
        self.dir(id).join(COMPOSE)
    }

    async fn write_previous(&self, id: &AppId, yaml: &str) -> Result<(), DomainError> {
        write_atomic(&self.dir(id), PREVIOUS, yaml).await.map(drop)
    }

    async fn read_previous(&self, id: &AppId) -> Result<Option<String>, DomainError> {
        read_optional(&self.dir(id).join(PREVIOUS)).await
    }

    async fn active_data(&self, id: &AppId) -> Result<Option<String>, DomainError> {
        Ok(super::data_location::active(&self.apps_dir, &self.files_root, id)
            .await?
            .map(|path| path.to_string_lossy().into_owned()))
    }

    async fn check_data_move(&self, id: &AppId, uuid: &str) -> Result<(), DomainError> {
        super::data_location::transfer(&self.apps_dir, &self.files_root, id, uuid, false).await
    }

    async fn move_data(&self, id: &AppId, uuid: &str) -> Result<(), DomainError> {
        super::data_location::transfer(&self.apps_dir, &self.files_root, id, uuid, true).await
    }

    async fn restore_location(&self, id: &AppId) -> Result<(), DomainError> {
        super::data_location::restore(&self.apps_dir, id).await
    }

    async fn ensure_data_dir(&self, id: &AppId) -> Result<bool, DomainError> {
        if self.active_data(id).await?.is_some() {
            return Ok(true);
        }
        let data = self.data(id);
        let existed = tokio::fs::try_exists(&data).await.map_err(io)?;
        tokio::fs::create_dir_all(&data).await.map_err(io)?;
        Ok(existed)
    }

    fn data_dir(&self, id: &AppId) -> String {
        self.data(id).to_string_lossy().into_owned()
    }

    async fn private_data_folder(&self, id: &AppId, path: &Path) -> bool {
        let data = match self.active_data(id).await {
            Ok(Some(data)) => PathBuf::from(data),
            Ok(None) => self.data(id),
            Err(_) => return false,
        };
        path.starts_with(&data)
            && tokio::fs::canonicalize(path).await.is_ok_and(|p| p == path)
            && tokio::fs::metadata(path).await.is_ok_and(|m| m.is_dir())
    }

    async fn remove_app(&self, id: &AppId) -> Result<(), DomainError> {
        remove_dir(&self.dir(id)).await
    }

    async fn remove_data(&self, id: &AppId) -> Result<(), DomainError> {
        // `AppData` itself could be a link somewhere else; never delete through one.
        let app_data = self.files_root.join(APP_DATA);
        match tokio::fs::symlink_metadata(&app_data).await {
            Ok(meta) if meta.file_type().is_symlink() => return Err(DomainError::Forbidden),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(()),
            Err(e) => return Err(io(e)),
            Ok(_) => {}
        }
        let data = self.data(id);
        let Some(trash) = &self.trash else {
            tracing::info!(app = %id, path = %data.display(), "deleting the app's data folder");
            return remove_dir(&data).await;
        };
        if tokio::fs::symlink_metadata(&data).await.is_err() {
            return Ok(());
        }
        let relative = RelativePath::parse(&format!("{APP_DATA}/{id}"))?;
        tracing::info!(app = %id, path = %data.display(), "moving the app's data folder to the trash");
        trash.put(&relative).await.map(drop)
    }

    async fn own_data_folders(
        &self,
        id: &AppId,
        folders: &[DataFolder],
        repair: bool,
    ) -> Result<OwnershipReport, DomainError> {
        let data = self
            .active_data(id)
            .await?
            .map(PathBuf::from)
            .unwrap_or_else(|| self.data(id));
        let folders = folders.to_vec();
        tokio::task::spawn_blocking(move || super::data_ownership::own_folders(&data, &folders, repair, ROOT))
            .await
            .map_err(|e| DomainError::external("apps folder", e))?
            .map_err(io)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn setup() -> (tempfile::TempDir, LocalAppFiles, AppId) {
        let dir = tempfile::tempdir().unwrap();
        let files = LocalAppFiles::new(&dir.path().join("apps"), &dir.path().join("files")).unwrap();
        (dir, files, AppId::parse("web").unwrap())
    }

    #[tokio::test]
    async fn writes_keeps_previous_and_removes() {
        let (dir, files, id) = setup();
        assert_eq!(files.read_compose(&id).await.unwrap(), None);
        let path = files.write_compose(&id, "v1").await.unwrap();
        assert_eq!(path, dir.path().join("apps/web/docker-compose.yml"));
        assert_eq!(files.compose_path(&id), path);
        files.write_previous(&id, "v1").await.unwrap();
        files.write_compose(&id, "v2").await.unwrap();
        assert_eq!(files.read_compose(&id).await.unwrap().as_deref(), Some("v2"));
        assert_eq!(files.read_previous(&id).await.unwrap().as_deref(), Some("v1"));
        assert_eq!(files.read_base(&id).await.unwrap(), None);
        files.write_base(&id, "base").await.unwrap();
        files.write_previous(&id, "base").await.unwrap();
        assert_eq!(files.read_previous(&id).await.unwrap().as_deref(), Some("base"));
        assert_eq!(files.read_base(&id).await.unwrap().as_deref(), Some("base"));
        assert_eq!(files.read_original(&id).await.unwrap(), None);
        files.write_original(&id, Some("store")).await.unwrap();
        assert_eq!(files.read_original(&id).await.unwrap().as_deref(), Some("store"));
        files.write_original(&id, None).await.unwrap();
        files.write_original(&id, None).await.unwrap();
        assert_eq!(files.read_original(&id).await.unwrap(), None);
        assert_eq!(files.read_approval(&id).await.unwrap(), None);
        files.write_approval(&id, "ab12").await.unwrap();
        assert_eq!(files.read_approval(&id).await.unwrap().as_deref(), Some("ab12\n"));
        files.remove_app(&id).await.unwrap();
        files.remove_app(&id).await.unwrap();
        assert!(!dir.path().join("apps/web").exists());
    }

    #[tokio::test]
    async fn data_folder_is_created_once_and_removed_on_request() {
        let (dir, files, id) = setup();
        assert!(!files.ensure_data_dir(&id).await.unwrap());
        assert!(files.ensure_data_dir(&id).await.unwrap());
        assert_eq!(
            files.data_dir(&id),
            dir.path().join("files/AppData/web").to_string_lossy()
        );
        files.remove_data(&id).await.unwrap();
        assert!(!dir.path().join("files/AppData/web").exists());
    }

    #[tokio::test]
    async fn data_goes_to_the_trash_when_there_is_one() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path().join("files");
        std::fs::create_dir_all(root.join("AppData/web")).unwrap();
        std::fs::write(root.join("AppData/web/db.sqlite"), "keep me").unwrap();
        let db = crate::db::memory().await.unwrap();
        let trash = Arc::new(crate::files::LocalTrash::open(&root, dir.path().join("trash"), db).unwrap());
        let files = LocalAppFiles::new(&dir.path().join("apps"), &root)
            .unwrap()
            .with_trash(trash.clone());
        let id = AppId::parse("web").unwrap();
        files.remove_data(&id).await.unwrap();
        assert!(!root.join("AppData/web").exists());
        let items = trash.list().await.unwrap();
        assert_eq!(items.len(), 1);
        assert_eq!(items[0].original_path.as_str(), "AppData/web");
        files.remove_data(&id).await.unwrap();
        assert_eq!(trash.list().await.unwrap().len(), 1, "nothing left to move");
    }

    #[tokio::test]
    async fn never_deletes_through_a_linked_app_data() {
        let (dir, files, id) = setup();
        let elsewhere = dir.path().join("elsewhere/web");
        std::fs::create_dir_all(&elsewhere).unwrap();
        std::fs::create_dir_all(dir.path().join("files")).unwrap();
        std::os::unix::fs::symlink(dir.path().join("elsewhere"), dir.path().join("files/AppData")).unwrap();
        assert!(matches!(
            files.remove_data(&id).await,
            Err(DomainError::Forbidden)
        ));
        assert!(elsewhere.exists());
    }
}
