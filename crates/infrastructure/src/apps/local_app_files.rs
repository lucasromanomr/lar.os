use std::path::{Path, PathBuf};

use async_trait::async_trait;
use lar_domain::DomainError;
use lar_domain::apps::{AppFiles, AppId, RenderSettings};

use super::compose_render::render;

const COMPOSE_FILE: &str = "docker-compose.yml";
/// Folder under the files root where apps keep their data (`/DATA/AppData` in store files).
const APP_DATA: &str = "AppData";

/// Compose files under `<LAR_DATA_DIR>/apps/<id>/`, app data under
/// `<LAR_FILES_ROOT>/AppData/<id>/`.
#[derive(Debug, Clone)]
pub struct LocalAppFiles {
    apps_dir: PathBuf,
    files_root: PathBuf,
}

impl LocalAppFiles {
    /// Both paths are made absolute: Compose reads relative bind paths from the
    /// compose file's folder, not from where Lar runs.
    pub fn new(apps_dir: &Path, files_root: &Path) -> Result<Self, DomainError> {
        let absolute = |p: &Path| std::path::absolute(p).map_err(|e| DomainError::external("apps folder", e));
        Ok(Self {
            apps_dir: absolute(apps_dir)?,
            files_root: absolute(files_root)?,
        })
    }

    fn dir(&self, app: &AppId) -> PathBuf {
        self.apps_dir.join(app.as_str())
    }
}

fn io(e: std::io::Error) -> DomainError {
    DomainError::external("apps folder", e)
}

async fn remove_dir(path: &Path) -> Result<(), DomainError> {
    match tokio::fs::remove_dir_all(path).await {
        Err(e) if e.kind() != std::io::ErrorKind::NotFound => Err(io(e)),
        _ => Ok(()),
    }
}

#[async_trait]
impl AppFiles for LocalAppFiles {
    async fn write(
        &self,
        app: &AppId,
        compose: &str,
        settings: &RenderSettings,
    ) -> Result<Vec<PathBuf>, DomainError> {
        let root = self.files_root.to_str().ok_or_else(|| {
            DomainError::Invalid("the files root must be a UTF-8 path to install apps".into())
        })?;
        let text = render(compose, settings, root)?;
        let dir = self.dir(app);
        tokio::fs::create_dir_all(&dir).await.map_err(io)?;
        let file = dir.join(COMPOSE_FILE);
        let temp = dir.join(format!("{COMPOSE_FILE}.tmp"));
        tokio::fs::write(&temp, text).await.map_err(io)?;
        tokio::fs::rename(&temp, &file).await.map_err(io)?;
        Ok(vec![file])
    }

    async fn files(&self, app: &AppId) -> Result<Vec<PathBuf>, DomainError> {
        let file = self.dir(app).join(COMPOSE_FILE);
        Ok(match tokio::fs::try_exists(&file).await.map_err(io)? {
            true => vec![file],
            false => vec![],
        })
    }

    async fn remove(&self, app: &AppId) -> Result<(), DomainError> {
        remove_dir(&self.dir(app)).await
    }

    async fn remove_data(&self, app: &AppId) -> Result<(), DomainError> {
        let app_data = self.files_root.join(APP_DATA);
        // A linked AppData could point anywhere; never delete through it.
        match tokio::fs::symlink_metadata(&app_data).await {
            Ok(meta) if meta.file_type().is_symlink() => {
                return Err(DomainError::Forbidden);
            }
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(()),
            Err(e) => return Err(io(e)),
            Ok(_) => {}
        }
        // `remove_dir_all` removes a link itself, never what it points to.
        remove_dir(&app_data.join(app.as_str())).await
    }
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]

    use std::collections::BTreeMap;

    use super::*;

    fn setup() -> (tempfile::TempDir, LocalAppFiles, AppId) {
        let dir = tempfile::tempdir().unwrap();
        let files = LocalAppFiles::new(&dir.path().join("apps"), &dir.path().join("files")).unwrap();
        (dir, files, AppId::parse("adminer").unwrap())
    }

    fn settings() -> RenderSettings {
        RenderSettings {
            vars: vec![("AppID".into(), "adminer".into())],
            ports: BTreeMap::new(),
        }
    }

    #[tokio::test]
    async fn writes_lists_and_removes_compose_files() {
        let (dir, files, id) = setup();
        assert!(files.files(&id).await.unwrap().is_empty());
        let compose = "services:\n  web:\n    image: x\n    volumes: ['/DATA/AppData/$AppID:/data']\n";
        let written = files.write(&id, compose, &settings()).await.unwrap();
        assert_eq!(written, [dir.path().join("apps/adminer/docker-compose.yml")]);
        assert_eq!(files.files(&id).await.unwrap(), written);
        let text = std::fs::read_to_string(&written[0]).unwrap();
        let expected = format!("{}/files/AppData/adminer:/data", dir.path().display());
        assert!(text.contains(&expected), "{text}");

        files.remove(&id).await.unwrap();
        assert!(files.files(&id).await.unwrap().is_empty());
        files.remove(&id).await.unwrap();
    }

    #[tokio::test]
    async fn removes_only_the_apps_data_folder() {
        let (dir, files, id) = setup();
        files.remove_data(&id).await.unwrap();
        let data = dir.path().join("files/AppData");
        std::fs::create_dir_all(data.join("adminer/db")).unwrap();
        std::fs::create_dir_all(data.join("other")).unwrap();
        files.remove_data(&id).await.unwrap();
        assert!(!data.join("adminer").exists());
        assert!(data.join("other").exists());
    }

    #[tokio::test]
    async fn refuses_to_delete_through_a_linked_app_data() {
        let (dir, files, id) = setup();
        let outside = dir.path().join("outside/adminer");
        std::fs::create_dir_all(&outside).unwrap();
        std::fs::create_dir_all(dir.path().join("files")).unwrap();
        std::os::unix::fs::symlink(dir.path().join("outside"), dir.path().join("files/AppData")).unwrap();
        let err = files.remove_data(&id).await.unwrap_err();
        assert!(matches!(err, DomainError::Forbidden));
        assert!(outside.exists());
    }
}
