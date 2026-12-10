use lar_domain::DomainError;
use lar_domain::cloud_drives::{AuthorizationPrompt, CloudDriveId, OAuthClient};

use super::CloudDriveDeps;

/// Use case: start (or restart) connecting the account of a saved drive.
#[derive(Debug, Clone)]
pub struct StartSignIn {
    deps: CloudDriveDeps,
}

impl StartSignIn {
    pub fn new(deps: CloudDriveDeps) -> Self {
        Self { deps }
    }

    /// Cancels any other sign-in in progress (only one runs at a time).
    /// A `client` given here replaces the drive's stored OAuth client.
    /// `Unavailable` when rclone is missing.
    pub async fn execute(
        &self,
        id: CloudDriveId,
        client: Option<OAuthClient>,
    ) -> Result<AuthorizationPrompt, DomainError> {
        let drive = {
            let _guard = self.deps.acquire().await;
            let drive = self.deps.repo.get(id).await?;
            self.deps.adopt_client(drive, client).await?
        };
        self.deps
            .sign_ins
            .begin(
                self.deps.authorizer.as_ref(),
                drive.id,
                drive.spec.provider,
                drive.spec.client,
            )
            .await
    }
}

#[cfg(test)]
mod tests {
    use std::sync::atomic::Ordering;

    use super::super::fakes::{Fixture, spec};
    use super::*;

    #[tokio::test]
    async fn a_new_sign_in_cancels_the_previous_one() {
        let fx = Fixture::new();
        let a = fx.repo.seed(spec("A"), None);
        let b = fx.repo.seed(spec("B"), None);
        let uc = StartSignIn::new(fx.deps());
        uc.execute(a.id, None).await.unwrap();
        assert_eq!(fx.dropped(), 0);
        let client = OAuthClient::parse("own", "secret").unwrap();
        uc.execute(b.id, Some(client)).await.unwrap();
        assert_eq!(fx.dropped(), 1, "the first rclone authorize was stopped");
        assert_eq!(fx.auth.begun.load(Ordering::SeqCst), 2);
        assert_eq!(
            *fx.auth.clients.lock().unwrap(),
            [
                Some("id.apps.googleusercontent.com".to_owned()),
                Some("own".to_owned())
            ]
        );
        // The new client is kept for the next sign-in and the token refreshes.
        assert_eq!(fx.repo.all()[1].spec.client.as_ref().unwrap().id(), "own");
    }

    #[tokio::test]
    async fn unknown_drive_is_not_found() {
        let fx = Fixture::new();
        assert!(matches!(
            StartSignIn::new(fx.deps()).execute(9, None).await,
            Err(DomainError::NotFound(_))
        ));
    }

    #[tokio::test(flavor = "multi_thread", worker_threads = 4)]
    async fn concurrent_starts_leave_exactly_one() {
        let fx = Fixture::new();
        let a = fx.repo.seed(spec("A"), None);
        let uc = StartSignIn::new(fx.deps());
        let tasks: Vec<_> = (0..8)
            .map(|_| {
                let uc = uc.clone();
                tokio::spawn(async move { uc.execute(a.id, None).await })
            })
            .collect();
        for t in tasks {
            t.await.unwrap().unwrap();
        }
        // Eight started, seven cancelled by the next one: one is left waiting.
        assert_eq!(fx.dropped(), 7);
    }
}
