//! The account and users features' state: the signed-in person's own profile, password and
//! sessions, and the administrators' list of accounts.

use std::sync::Arc;

use lar_api::account::AccountState;
use lar_api::users::UsersState;
use lar_application::account::{
    ChangePassword, GetAvatar, GetProfile, ListSessions, RevokeOtherSessions, RevokeSession, SetAvatar,
    TouchSession, UpdateProfile,
};
use lar_application::users::{CreateUser, DeleteUser, ListUsers, ResetUserPassword, UpdateUserRole};
use lar_domain::auth::{Clock, PasswordHasher};
use lar_infrastructure::SqlitePool;
use lar_infrastructure::account::{SqliteAccountStore, SqliteSessionDirectory};
use lar_infrastructure::users::SqliteUserAdmin;

/// Builds the use cases over the database.
pub fn build(
    db: SqlitePool,
    hasher: Arc<dyn PasswordHasher>,
    clock: Arc<dyn Clock>,
) -> (AccountState, UsersState) {
    let store = Arc::new(SqliteAccountStore::new(db.clone()));
    let sessions = Arc::new(SqliteSessionDirectory::new(db.clone()));
    let admin = Arc::new(SqliteUserAdmin::new(db));
    let users = UsersState {
        list: ListUsers::new(admin.clone()),
        create: CreateUser::new(admin.clone(), hasher.clone()),
        update_role: UpdateUserRole::new(admin.clone()),
        reset_password: ResetUserPassword::new(admin.clone(), hasher.clone()),
        delete: DeleteUser::new(admin),
        avatar: GetAvatar::new(store.clone()),
    };
    let account = AccountState {
        profile: GetProfile::new(store.clone()),
        update_profile: UpdateProfile::new(store.clone()),
        avatar: GetAvatar::new(store.clone()),
        set_avatar: SetAvatar::new(store.clone()),
        change_password: ChangePassword::new(store, hasher, sessions.clone()),
        sessions: ListSessions::new(sessions.clone(), clock.clone()),
        revoke: RevokeSession::new(sessions.clone()),
        revoke_others: RevokeOtherSessions::new(sessions.clone()),
        touch: TouchSession::new(sessions, clock),
    };
    (account, users)
}
