use std::io;
use std::path::{Path, PathBuf};
use std::time::Duration;

use async_trait::async_trait;
use lar_domain::DomainError;
use lar_domain::shares::{IncludeChange, SambaConfig, includes_file};
use tokio::io::AsyncWriteExt;

use super::command::run_at;
use super::smb_conf_include;

/// How long `testparm` may take on a small file.
const TESTPARM_LIMIT: Duration = Duration::from_secs(15);

/// LarOS's Samba include file (`LAR_SAMBA_CONF`), checked with `testparm` and
/// replaced atomically; and the main `smb.conf`, which LarOS only reads, except
/// to add the one `include =` line for its file (see `smb_conf_include`).
#[derive(Debug, Clone)]
pub struct SambaConfFile {
    path: PathBuf,
    shown: String,
    main: PathBuf,
    testparm: PathBuf,
}

impl SambaConfFile {
    /// `path` is LarOS's include file (made absolute, so the `include =` line
    /// matches); `main` is Samba's own `smb.conf`.
    pub fn new(path: &Path, main: PathBuf) -> Result<Self, DomainError> {
        let path = std::path::absolute(path).map_err(|e| DomainError::external("samba config path", e))?;
        let shown = path
            .to_str()
            .ok_or_else(|| DomainError::Invalid("the Samba config path must be UTF-8".into()))?
            .to_owned();
        Ok(Self {
            path,
            shown,
            main,
            testparm: "testparm".into(),
        })
    }

    /// Checks configurations with this program instead of `testparm` from `PATH`.
    pub fn with_testparm(mut self, testparm: PathBuf) -> Self {
        self.testparm = testparm;
        self
    }

    /// A sibling of the include file, so the final rename stays on one filesystem.
    /// Changes are serialised by the caller; the pid keeps two LarOS processes apart.
    fn sibling(&self, purpose: &str) -> PathBuf {
        let mut name = self.path.file_name().unwrap_or_default().to_os_string();
        name.push(format!(".{purpose}-{}", std::process::id()));
        self.path.with_file_name(name)
    }

    async fn write_new(&self, target: &Path, text: &str) -> io::Result<()> {
        if let Some(dir) = target.parent() {
            tokio::fs::create_dir_all(dir).await?;
        }
        let mut file = tokio::fs::File::create(target).await?;
        file.write_all(text.as_bytes()).await?;
        file.sync_all().await
    }
}

fn io_error(e: io::Error) -> DomainError {
    DomainError::external("samba config", e)
}

/// The reason Samba gave, short enough for a message.
pub(super) fn reason(stderr: &str) -> String {
    let line = stderr
        .lines()
        .rev()
        .find(|l| !l.trim().is_empty())
        .unwrap_or("rejected");
    line.chars().take(200).collect()
}

#[async_trait]
impl SambaConfig for SambaConfFile {
    async fn validate(&self, text: &str) -> Result<(), DomainError> {
        let candidate = self.sibling("check");
        self.write_new(&candidate, text).await.map_err(io_error)?;
        let outcome = run_at(
            "testparm",
            &self.testparm,
            ["-s".as_ref(), "--suppress-prompt".as_ref(), candidate.as_os_str()],
            None,
            TESTPARM_LIMIT,
        )
        .await;
        let _ = tokio::fs::remove_file(&candidate).await;
        let finished = outcome?;
        // testparm still exits 0 on parameters it does not know; those count as errors too.
        if !finished.success() || finished.stderr.contains("nknown parameter") {
            return Err(DomainError::Invalid(format!(
                "Samba refused the configuration: {}",
                reason(&finished.stderr)
            )));
        }
        Ok(())
    }

    async fn install(&self, text: &str) -> Result<(), DomainError> {
        let staged = self.sibling("new");
        if let Err(e) = self.write_new(&staged, text).await {
            let _ = tokio::fs::remove_file(&staged).await;
            return Err(io_error(e));
        }
        // rename(2) swaps the file in one step: Samba reads the old or the new file, never half.
        tokio::fs::rename(&staged, &self.path).await.map_err(io_error)
    }

    fn path(&self) -> &str {
        &self.shown
    }

    async fn is_included(&self) -> Result<bool, DomainError> {
        match tokio::fs::read_to_string(&self.main).await {
            Ok(text) => Ok(includes_file(&text, &self.shown)),
            Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(false),
            Err(e) => Err(DomainError::Read {
                what: "smb.conf",
                reason: e.to_string(),
            }),
        }
    }

    async fn add_include(&self) -> Result<IncludeChange, DomainError> {
        smb_conf_include::add_include(&self.main, &self.shown, &self.testparm).await
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn conf(dir: &Path) -> SambaConfFile {
        SambaConfFile::new(&dir.join("samba/lar.conf"), dir.join("smb.conf")).unwrap()
    }

    #[tokio::test]
    async fn install_replaces_the_file_and_leaves_no_temporary() {
        let tmp = tempfile::tempdir().unwrap();
        let conf = conf(tmp.path());
        conf.install("first\n").await.unwrap();
        conf.install("second\n").await.unwrap();
        let dir = tmp.path().join("samba");
        assert_eq!(std::fs::read_to_string(dir.join("lar.conf")).unwrap(), "second\n");
        assert_eq!(std::fs::read_dir(dir).unwrap().count(), 1);
    }

    #[tokio::test]
    async fn checks_the_include_line_of_smb_conf() {
        let tmp = tempfile::tempdir().unwrap();
        let conf = conf(tmp.path());
        assert!(!conf.is_included().await.unwrap(), "no smb.conf at all");
        std::fs::write(tmp.path().join("smb.conf"), "[global]\n   workgroup = HOME\n").unwrap();
        assert!(!conf.is_included().await.unwrap());
        let line = format!("[global]\n   include = {}\n", conf.path());
        std::fs::write(tmp.path().join("smb.conf"), line).unwrap();
        assert!(conf.is_included().await.unwrap());
    }

    #[tokio::test]
    async fn add_include_uses_our_path_and_then_reads_as_included() {
        let tmp = tempfile::tempdir().unwrap();
        std::fs::write(tmp.path().join("smb.conf"), "[global]\n   workgroup = HOME\n").unwrap();
        let conf = conf(tmp.path()).with_testparm("true".into());
        assert_eq!(conf.add_include().await.unwrap(), IncludeChange::Added);
        assert!(conf.is_included().await.unwrap());
        assert_eq!(conf.add_include().await.unwrap(), IncludeChange::AlreadyPresent);
    }

    #[test]
    fn relative_paths_become_absolute() {
        let conf = SambaConfFile::new(
            Path::new("data/samba/lar.conf"),
            PathBuf::from("/etc/samba/smb.conf"),
        )
        .unwrap();
        assert!(conf.path().starts_with('/'));
        assert!(conf.path().ends_with("data/samba/lar.conf"));
    }

    #[tokio::test]
    async fn validate_without_testparm_is_unavailable_and_cleans_up() {
        if which("testparm") {
            return; // a machine with Samba checks for real; covered on the Pi
        }
        let tmp = tempfile::tempdir().unwrap();
        let conf = conf(tmp.path());
        let err = conf.validate("[x]\n   path = /tmp\n").await.unwrap_err();
        assert!(matches!(err, DomainError::Unavailable("testparm")), "{err:?}");
        assert_eq!(std::fs::read_dir(tmp.path().join("samba")).unwrap().count(), 0);
    }

    fn which(program: &str) -> bool {
        std::env::var_os("PATH")
            .is_some_and(|paths| std::env::split_paths(&paths).any(|dir| dir.join(program).is_file()))
    }

    #[test]
    fn reason_keeps_the_last_line_short() {
        assert_eq!(reason("Load smb config\nERROR: bad\n\n"), "ERROR: bad");
        assert_eq!(reason(""), "rejected");
        assert_eq!(reason(&"x".repeat(500)).len(), 200);
    }
}
