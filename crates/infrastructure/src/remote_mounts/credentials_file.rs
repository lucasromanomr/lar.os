//! The root-only file that hands an SMB login to `mount.cifs`, so the
//! password never appears on a command line (visible in `ps`).

use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};

use lar_domain::DomainError;
use lar_domain::remote_mounts::{RemoteMountId, SmbLogin};
use tokio::io::AsyncWriteExt;

/// Directory of credentials files (`<LAR_DATA_DIR>/remote-mounts`, mode 0700).
#[derive(Debug, Clone)]
pub struct CredentialsDir {
    dir: PathBuf,
}

fn io(e: std::io::Error) -> DomainError {
    DomainError::external("credentials file", e)
}

impl CredentialsDir {
    /// `dir` is created on first use.
    pub fn new(dir: PathBuf) -> Self {
        Self { dir }
    }

    /// Creates the directory as 0700, refusing a symlink in its place.
    async fn ensure_dir(&self) -> Result<(), DomainError> {
        tokio::fs::create_dir_all(&self.dir).await.map_err(io)?;
        let meta = tokio::fs::symlink_metadata(&self.dir).await.map_err(io)?;
        if !meta.is_dir() {
            return Err(DomainError::external(
                "credentials file",
                "the directory is not a plain directory",
            ));
        }
        tokio::fs::set_permissions(&self.dir, std::fs::Permissions::from_mode(0o700))
            .await
            .map_err(io)
    }

    /// Writes `<id>.credentials` atomically with mode 0600: a fresh temporary
    /// file (never an existing one, so its mode is ours) renamed into place.
    pub async fn write(&self, id: RemoteMountId, login: &SmbLogin) -> Result<PathBuf, DomainError> {
        self.ensure_dir().await?;
        let path = self.path(id);
        let tmp = self.dir.join(format!("{id}.credentials.tmp"));
        remove_if_there(&tmp).await?;
        if let Err(e) = write_new(&tmp, &path, login).await {
            // Best effort: the temporary file may hold the password.
            let _ = remove_if_there(&tmp).await;
            return Err(e);
        }
        Ok(path)
    }

    /// Deletes the file of `id`, if there is one.
    pub async fn remove(&self, id: RemoteMountId) -> Result<(), DomainError> {
        remove_if_there(&self.path(id)).await
    }

    fn path(&self, id: RemoteMountId) -> PathBuf {
        self.dir.join(format!("{id}.credentials"))
    }
}

/// Writes the login to the fresh file `tmp` and renames it to `path`.
async fn write_new(tmp: &Path, path: &Path, login: &SmbLogin) -> Result<(), DomainError> {
    let mut file = tokio::fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .mode(0o600)
        .open(tmp)
        .await
        .map_err(io)?;
    // Validated values hold no line breaks, so each stays on its own line.
    let body = format!(
        "username={}\npassword={}\n",
        login.username.as_str(),
        login.password.expose()
    );
    file.write_all(body.as_bytes()).await.map_err(io)?;
    file.sync_all().await.map_err(io)?;
    drop(file);
    tokio::fs::rename(tmp, path).await.map_err(io)
}

async fn remove_if_there(path: &Path) -> Result<(), DomainError> {
    match tokio::fs::remove_file(path).await {
        Ok(()) => Ok(()),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(()),
        Err(e) => Err(io(e)),
    }
}

#[cfg(test)]
mod tests {
    use lar_domain::remote_mounts::{Secret, SmbUsername};

    use super::*;

    fn login() -> SmbLogin {
        SmbLogin {
            username: SmbUsername::parse("lucas").unwrap(),
            password: Secret::parse("p,w=1").unwrap(),
        }
    }

    #[tokio::test]
    async fn writes_a_private_file_and_removes_it() {
        let tmp = tempfile::tempdir().unwrap();
        let creds = CredentialsDir::new(tmp.path().join("remote-mounts"));
        let path = creds.write(7, &login()).await.unwrap();
        assert_eq!(
            std::fs::read_to_string(&path).unwrap(),
            "username=lucas\npassword=p,w=1\n"
        );
        assert_eq!(
            std::fs::metadata(&path).unwrap().permissions().mode() & 0o777,
            0o600
        );
        let dir_mode = std::fs::metadata(tmp.path().join("remote-mounts"))
            .unwrap()
            .permissions()
            .mode();
        assert_eq!(dir_mode & 0o777, 0o700);
        creds.remove(7).await.unwrap();
        assert!(!path.exists());
        creds.remove(7).await.unwrap();
    }

    #[tokio::test]
    async fn replaces_a_stale_temporary_file_with_loose_permissions() {
        let tmp = tempfile::tempdir().unwrap();
        let dir = tmp.path().join("remote-mounts");
        std::fs::create_dir(&dir).unwrap();
        let stale = dir.join("7.credentials.tmp");
        std::fs::write(&stale, "old").unwrap();
        std::fs::set_permissions(&stale, std::fs::Permissions::from_mode(0o666)).unwrap();
        let path = CredentialsDir::new(dir).write(7, &login()).await.unwrap();
        assert_eq!(
            std::fs::metadata(&path).unwrap().permissions().mode() & 0o777,
            0o600
        );
        assert!(!stale.exists());
    }

    #[tokio::test]
    async fn a_failed_rename_leaves_no_temporary_file() {
        let tmp = tempfile::tempdir().unwrap();
        let dir = tmp.path().join("remote-mounts");
        // A directory where the file goes makes the rename fail.
        std::fs::create_dir_all(dir.join("7.credentials/x")).unwrap();
        assert!(CredentialsDir::new(dir.clone()).write(7, &login()).await.is_err());
        assert!(!dir.join("7.credentials.tmp").exists());
    }

    #[tokio::test]
    async fn refuses_a_symlinked_directory() {
        let tmp = tempfile::tempdir().unwrap();
        let dir = tmp.path().join("remote-mounts");
        std::os::unix::fs::symlink(tmp.path(), &dir).unwrap();
        assert!(CredentialsDir::new(dir).write(1, &login()).await.is_err());
    }
}
