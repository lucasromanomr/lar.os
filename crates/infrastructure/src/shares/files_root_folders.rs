use std::io;
use std::path::PathBuf;

use async_trait::async_trait;
use lar_domain::DomainError;
use lar_domain::files::RelativePath;
use lar_domain::shares::ShareFolders;

/// Finds shared folders inside `LAR_FILES_ROOT`, following symlinks and
/// refusing any that lead outside it.
#[derive(Debug, Clone)]
pub struct FilesRootFolders {
    root: PathBuf,
}

impl FilesRootFolders {
    pub fn new(root: PathBuf) -> Self {
        Self { root }
    }
}

#[async_trait]
impl ShareFolders for FilesRootFolders {
    async fn resolve(&self, path: &RelativePath) -> Result<String, DomainError> {
        let root = tokio::fs::canonicalize(&self.root)
            .await
            .map_err(|e| DomainError::external("files root", e))?;
        let real = match tokio::fs::canonicalize(root.join(path.as_str())).await {
            Ok(real) => real,
            Err(e) if matches!(e.kind(), io::ErrorKind::NotFound | io::ErrorKind::NotADirectory) => {
                return Err(DomainError::NotFound(path.to_string()));
            }
            Err(e) => return Err(DomainError::external("files", e)),
        };
        if !real.starts_with(&root) {
            return Err(DomainError::Forbidden);
        }
        let meta = tokio::fs::metadata(&real)
            .await
            .map_err(|e| DomainError::external("files", e))?;
        if !meta.is_dir() {
            return Err(DomainError::Invalid(format!("{path} is not a folder")));
        }
        real.into_os_string()
            .into_string()
            .map_err(|_| DomainError::Invalid(format!("{path} has a name Samba cannot use")))
    }
}

#[cfg(test)]
mod tests {
    use std::fs;
    use std::os::unix::fs::symlink;

    use super::*;

    fn rel(p: &str) -> RelativePath {
        RelativePath::parse(p).unwrap()
    }

    #[tokio::test]
    async fn resolves_folders_and_links_inside_the_root() {
        let tmp = tempfile::tempdir().unwrap();
        let root = tmp.path().join("files");
        fs::create_dir_all(root.join("Media/Movies")).unwrap();
        symlink(root.join("Media"), root.join("Shortcut")).unwrap();
        let folders = FilesRootFolders::new(root.clone());
        let real_root = fs::canonicalize(&root).unwrap();

        let got = folders.resolve(&rel("Media/Movies")).await.unwrap();
        assert_eq!(PathBuf::from(got), real_root.join("Media/Movies"));
        let got = folders.resolve(&rel("Shortcut")).await.unwrap();
        assert_eq!(PathBuf::from(got), real_root.join("Media"));
        let got = folders.resolve(&RelativePath::root()).await.unwrap();
        assert_eq!(PathBuf::from(got), real_root);
    }

    #[tokio::test]
    async fn refuses_missing_files_and_links_out() {
        let tmp = tempfile::tempdir().unwrap();
        let root = tmp.path().join("files");
        fs::create_dir_all(&root).unwrap();
        fs::create_dir_all(tmp.path().join("secret")).unwrap();
        fs::write(root.join("a.txt"), "x").unwrap();
        symlink(tmp.path().join("secret"), root.join("out")).unwrap();
        let folders = FilesRootFolders::new(root);

        assert!(matches!(
            folders.resolve(&rel("nope")).await,
            Err(DomainError::NotFound(_))
        ));
        assert!(matches!(
            folders.resolve(&rel("a.txt")).await,
            Err(DomainError::Invalid(_))
        ));
        assert!(matches!(
            folders.resolve(&rel("a.txt/x")).await,
            Err(DomainError::NotFound(_))
        ));
        assert!(matches!(
            folders.resolve(&rel("out")).await,
            Err(DomainError::Forbidden)
        ));
    }
}
