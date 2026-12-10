use std::time::Duration;

use async_trait::async_trait;
use lar_domain::DomainError;
use lar_domain::auth::Username;
use lar_domain::shares::{SambaUsers, SmbPassword, ensure_smb_user};

use super::command::run;

/// How long each account tool may take.
const LIMIT: Duration = Duration::from_secs(15);

/// Samba's passdb through `smbpasswd`, creating the system account Samba
/// needs with `useradd` (no home, no login shell) when it is missing.
#[derive(Debug, Clone, Default)]
pub struct SmbpasswdUsers;

impl SmbpasswdUsers {
    /// Makes sure a system account named `user` exists. It cannot log in;
    /// it only lets Samba accept the name (files are written as root).
    async fn ensure_account(&self, user: &Username) -> Result<(), DomainError> {
        let found = run("id", ["-u", "--", user.as_str()], None, LIMIT).await?;
        if found.success() {
            return Ok(());
        }
        let added = run(
            "useradd",
            [
                "--system",
                "--no-create-home",
                "--shell",
                "/usr/sbin/nologin",
                "--",
                user.as_str(),
            ],
            None,
            LIMIT,
        )
        .await?;
        if !added.success() {
            return Err(DomainError::external("useradd", added.stderr));
        }
        tracing::info!(user = %user, "created a system account for file sharing");
        Ok(())
    }
}

/// What `smbpasswd -s` reads: the new password twice, one per line.
fn smbpasswd_input(password: &SmbPassword) -> Vec<u8> {
    format!("{0}\n{0}\n", password.expose()).into_bytes()
}

#[async_trait]
impl SambaUsers for SmbpasswdUsers {
    async fn set_password(&self, user: &Username, password: &SmbPassword) -> Result<(), DomainError> {
        // Checked again here: the name goes on a command line.
        ensure_smb_user(user)?;
        if !tokio::fs::try_exists("/usr/bin/smbpasswd").await.unwrap_or(false)
            && !tokio::fs::try_exists("/usr/local/bin/smbpasswd")
                .await
                .unwrap_or(false)
        {
            return Err(DomainError::Unavailable("samba"));
        }
        self.ensure_account(user).await?;
        // -s: read the password from stdin, never from arguments; -a: add or update.
        let input = smbpasswd_input(password);
        let out = run("smbpasswd", ["-s", "-a", user.as_str()], Some(&input), LIMIT).await?;
        if !out.success() {
            return Err(DomainError::external("smbpasswd", out.stderr));
        }
        tracing::info!(user = %user, "share password set");
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn input_is_the_password_twice() {
        let pw = SmbPassword::parse("hunter2hunter2").unwrap();
        assert_eq!(smbpasswd_input(&pw), b"hunter2hunter2\nhunter2hunter2\n");
    }

    #[tokio::test]
    async fn refuses_option_like_names_before_running_anything() {
        let pw = SmbPassword::parse("hunter2hunter2").unwrap();
        let err = SmbpasswdUsers
            .set_password(&Username::parse("-rf").unwrap(), &pw)
            .await
            .unwrap_err();
        assert!(matches!(err, DomainError::Invalid(_)), "{err:?}");
    }

    #[tokio::test]
    async fn without_samba_is_unavailable() {
        if std::path::Path::new("/usr/bin/smbpasswd").exists() {
            return;
        }
        let pw = SmbPassword::parse("hunter2hunter2").unwrap();
        let err = SmbpasswdUsers
            .set_password(&Username::parse("lucas").unwrap(), &pw)
            .await
            .unwrap_err();
        assert!(matches!(err, DomainError::Unavailable("samba")), "{err:?}");
    }
}
