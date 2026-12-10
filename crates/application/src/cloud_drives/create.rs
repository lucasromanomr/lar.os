use lar_domain::DomainError;
use lar_domain::cloud_drives::{AuthorizationPrompt, CloudDriveSpec};

use super::{CloudDriveDeps, CloudDriveView};

/// A new drive and the start of its sign-in.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CreatedCloudDrive {
    pub view: CloudDriveView,
    /// What the user opens to sign in, or why the sign-in could not start
    /// (the drive is saved either way; the sign-in can be started again).
    pub sign_in: Result<AuthorizationPrompt, String>,
}

/// Use case: save a new cloud drive and start connecting its account.
#[derive(Debug, Clone)]
pub struct CreateCloudDrive {
    deps: CloudDriveDeps,
}

impl CreateCloudDrive {
    pub fn new(deps: CloudDriveDeps) -> Self {
        Self { deps }
    }

    /// `Conflict` when the name is taken. A sign-in that cannot start (rclone
    /// missing, port busy) does not undo the save: it is reported in
    /// `sign_in` with a message fit for the user.
    pub async fn execute(&self, spec: CloudDriveSpec) -> Result<CreatedCloudDrive, DomainError> {
        let drive = self.deps.repo.insert(&spec).await?;
        let sign_in = self
            .deps
            .sign_ins
            .begin(
                self.deps.authorizer.as_ref(),
                drive.id,
                spec.provider,
                spec.client.clone(),
            )
            .await
            .map_err(|e| match e {
                DomainError::Read { .. } | DomainError::External { .. } => {
                    tracing::warn!(error = %e, "cloud drive sign-in did not start");
                    "the sign-in could not start; try again".to_owned()
                }
                other => other.to_string(),
            });
        Ok(CreatedCloudDrive {
            view: self.deps.view(drive).await?,
            sign_in,
        })
    }
}

#[cfg(test)]
mod tests {
    use lar_domain::cloud_drives::CloudDriveStatus;

    use super::super::fakes::{Fixture, spec};
    use super::*;

    #[tokio::test]
    async fn saves_and_starts_the_sign_in() {
        let fx = Fixture::new();
        let created = CreateCloudDrive::new(fx.deps())
            .execute(spec("Drive"))
            .await
            .unwrap();
        assert_eq!(created.view.status, CloudDriveStatus::NotConnected);
        assert!(
            created
                .sign_in
                .unwrap()
                .auth_url
                .starts_with("https://accounts.google.com/")
        );
        assert_eq!(fx.repo.all().len(), 1);
    }

    #[tokio::test]
    async fn duplicate_names_are_conflicts() {
        let fx = Fixture::new();
        let uc = CreateCloudDrive::new(fx.deps());
        uc.execute(spec("Drive")).await.unwrap();
        assert!(matches!(
            uc.execute(spec("Drive")).await,
            Err(DomainError::Conflict(_))
        ));
    }
}
