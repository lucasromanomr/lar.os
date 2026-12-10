use async_trait::async_trait;

use super::SmbPassword;
use crate::DomainError;
use crate::auth::Username;

/// Port: Samba's own user database (passdb).
#[async_trait]
pub trait SambaUsers: Send + Sync {
    /// Creates or updates `user`'s share password. The password goes to Samba
    /// only (never to arguments, logs or LarOS's database). Creates the matching
    /// system account first when it is missing, as Samba requires one.
    async fn set_password(&self, user: &Username, password: &SmbPassword) -> Result<(), DomainError>;
}
