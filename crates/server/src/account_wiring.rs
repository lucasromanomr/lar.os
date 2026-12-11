//! The account feature's state: profile, avatar, password and sessions of the signed-in user.

use std::sync::Arc;

use lar_api::account::AccountState;
use lar_application::account::{
    ChangePassword, GetAvatar, GetProfile, ListSessions, RevokeOtherSessions, RevokeSession, SetAvatar,
    TouchSession, UpdateProfile,
};
use lar_domain::auth::{Clock, PasswordHasher};
use lar_infrastructure::SqlitePool;
use lar_infrastructure::account::{SqliteAccountStore, SqliteSessionDirectory};

/// Builds the use cases over the database.
pub fn build(db: SqlitePool, hasher: Arc<dyn PasswordHasher>, clock: Arc<dyn Clock>) -> AccountState {
    let store = Arc::new(SqliteAccountStore::new(db.clone()));
    let sessions = Arc::new(SqliteSessionDirectory::new(db));
    AccountState {
        profile: GetProfile::new(store.clone()),
        update_profile: UpdateProfile::new(store.clone()),
        avatar: GetAvatar::new(store.clone()),
        set_avatar: SetAvatar::new(store.clone()),
        change_password: ChangePassword::new(store, hasher, sessions.clone()),
        sessions: ListSessions::new(sessions.clone(), clock.clone()),
        revoke: RevokeSession::new(sessions.clone()),
        revoke_others: RevokeOtherSessions::new(sessions.clone()),
        touch: TouchSession::new(sessions, clock),
    }
}
