//! Proving the current password before a two-factor change.

use lar_domain::DomainError;
use lar_domain::account::AccountStore;
use lar_domain::auth::PasswordHasher;

/// Fails with `account_wrong_password` unless `password` is the user's current one, so a
/// session left open on someone else's screen cannot turn two-factor off.
// shortcut: no attempt limit; the caller already holds a session and argon2 is slow.
pub(super) async fn check_password(
    accounts: &dyn AccountStore,
    hasher: &dyn PasswordHasher,
    user_id: i64,
    password: &str,
) -> Result<(), DomainError> {
    let hash = accounts.password_hash(user_id).await?;
    if hasher.verify(password, Some(&hash)).await? {
        return Ok(());
    }
    Err(DomainError::invalid(
        "account_wrong_password",
        "the current password is wrong",
    ))
}
