use lar_domain::DomainError;
use lar_domain::auth::{UserRepository, Username};
use lar_domain::shares::ensure_smb_user;

/// Every user given must be a LarOS account whose name Samba can use.
pub(super) async fn check_users(users: &dyn UserRepository, names: &[Username]) -> Result<(), DomainError> {
    for name in names {
        ensure_smb_user(name)?;
        if users.find_credentials(name).await?.is_none() {
            return Err(DomainError::Invalid(format!("there is no user named {name}")));
        }
    }
    Ok(())
}
