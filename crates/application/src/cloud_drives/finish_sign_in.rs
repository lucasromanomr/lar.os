use lar_domain::DomainError;
use lar_domain::cloud_drives::{CloudDriveId, CloudDriveStatus, OAuthClient, OAuthToken, render_config};

use super::{CloudDriveDeps, CloudDriveView};

/// How the user finishes connecting an account.
#[derive(Debug, Clone)]
pub enum SignInAnswer {
    /// The address the browser landed on after the sign-in
    /// (`http://127.0.0.1:53682/?state=...&code=...`), for the sign-in Lar started.
    RedirectUrl(String),
    /// A token made with `rclone authorize "drive"` on another computer,
    /// with the OAuth client it was made with, if it was not rclone's own.
    Token {
        token: OAuthToken,
        client: Option<OAuthClient>,
    },
}

/// Use case: finish connecting an account, save its token and mount the drive.
#[derive(Debug, Clone)]
pub struct FinishSignIn {
    deps: CloudDriveDeps,
}

impl FinishSignIn {
    pub fn new(deps: CloudDriveDeps) -> Self {
        Self { deps }
    }

    /// Gets the token (from the waiting rclone, or as pasted), writes the
    /// drive's rclone config and mounts it right away. A drive that is mounted
    /// (or restarting with a revoked token) is detached first. A failed mount
    /// shows in the status, like any mount.
    ///
    /// The exchange with the provider happens before the lock is taken, so a
    /// slow answer from Google never holds up other drives.
    pub async fn execute(
        &self,
        id: CloudDriveId,
        answer: SignInAnswer,
    ) -> Result<CloudDriveView, DomainError> {
        let (token, client) = match answer {
            SignInAnswer::RedirectUrl(pasted) => {
                let (started, callback) = self.deps.sign_ins.take(id, &pasted)?;
                (started.pending.complete(&callback).await?, started.client)
            }
            SignInAnswer::Token { token, client } => {
                self.deps.sign_ins.cancel(id);
                (token, client)
            }
        };
        let _guard = self.deps.acquire().await;
        // Read again under the lock: it may have been deleted meanwhile.
        let drive = self.deps.repo.get(id).await?;
        // The token only refreshes with the client that made it: keep that one.
        let drive = self.deps.adopt_client(drive, client).await?;
        let current = self.deps.view(drive).await?;
        let drive = match current.status {
            CloudDriveStatus::Mounted(_) | CloudDriveStatus::Mounting => {
                self.deps.unmount_now(current.drive, true).await?.drive
            }
            _ => current.drive,
        };
        let config = render_config(drive.spec.provider, &token, drive.spec.client.as_ref());
        self.deps.configs.write(drive.id, &config).await?;
        self.deps.forget(drive.id);
        self.deps.mount_now(drive).await
    }
}

#[cfg(test)]
mod tests {
    use lar_domain::cloud_drives::ProcessState;

    use super::super::StartSignIn;
    use super::super::fakes::{ANSWER, Fixture, TOKEN, spec};
    use super::*;

    #[tokio::test]
    async fn the_copied_address_connects_and_mounts() {
        let fx = Fixture::new();
        let d = fx.repo.seed(spec("Drive"), None);
        StartSignIn::new(fx.deps()).execute(d.id, None).await.unwrap();
        let uc = FinishSignIn::new(fx.deps());
        // A wrong address keeps the sign-in waiting.
        let wrong = uc
            .execute(
                d.id,
                SignInAnswer::RedirectUrl("http://127.0.0.1:53682/?state=zz&code=c".into()),
            )
            .await;
        assert!(matches!(wrong, Err(DomainError::Invalid(_))));
        let view = uc
            .execute(d.id, SignInAnswer::RedirectUrl(ANSWER.into()))
            .await
            .unwrap();
        assert!(view.status.is_mounted());
        assert_eq!(
            fx.configs.text(d.id).unwrap(),
            format!(
                "[lar]\ntype = drive\nscope = drive\ntoken = {TOKEN}\n\
                 client_id = id.apps.googleusercontent.com\nclient_secret = GOCSPX-s\n"
            )
        );
        // The sign-in is used up.
        assert!(matches!(
            uc.execute(d.id, SignInAnswer::RedirectUrl(ANSWER.into())).await,
            Err(DomainError::Conflict(_))
        ));
    }

    #[tokio::test]
    async fn the_answer_must_belong_to_this_drive() {
        let fx = Fixture::new();
        let a = fx.repo.seed(spec("A"), None);
        let b = fx.repo.seed(spec("B"), None);
        StartSignIn::new(fx.deps()).execute(a.id, None).await.unwrap();
        assert!(matches!(
            FinishSignIn::new(fx.deps())
                .execute(b.id, SignInAnswer::RedirectUrl(ANSWER.into()))
                .await,
            Err(DomainError::Conflict(_))
        ));
    }

    #[tokio::test]
    async fn a_pasted_token_with_own_client_reconnects_a_restarting_drive() {
        let fx = Fixture::new();
        let d = fx.connected("Drive", Some("/DATA/Volumes/Drive"));
        fx.mounter.set_process(
            d.id,
            ProcessState::Restarting {
                attempt: 3,
                last_error: "invalid_grant".into(),
            },
        );
        let view = FinishSignIn::new(fx.deps())
            .execute(
                d.id,
                SignInAnswer::Token {
                    token: OAuthToken::parse(TOKEN).unwrap(),
                    client: Some(OAuthClient::parse("cid", "csecret").unwrap()),
                },
            )
            .await
            .unwrap();
        assert!(view.status.is_mounted());
        assert!(
            fx.configs
                .text(d.id)
                .unwrap()
                .ends_with("client_id = cid\nclient_secret = csecret\n")
        );
        assert_eq!(
            fx.mounter.calls(),
            ["unmount /DATA/Volumes/Drive force=true", "mount Drive reuse="]
        );
    }

    #[tokio::test]
    async fn a_refused_code_saves_nothing() {
        let fx = Fixture::new();
        let d = fx.repo.seed(spec("Drive"), None);
        StartSignIn::new(fx.deps()).execute(d.id, None).await.unwrap();
        let e = FinishSignIn::new(fx.deps())
            .execute(
                d.id,
                SignInAnswer::RedirectUrl("http://127.0.0.1:53682/?state=st&code=bad".into()),
            )
            .await;
        assert!(matches!(e, Err(DomainError::Invalid(_))));
        assert_eq!(fx.configs.text(d.id), None);
    }
}
