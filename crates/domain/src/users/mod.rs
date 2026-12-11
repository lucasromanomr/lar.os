//! Several people on one server: administrators manage the accounts, each with a role.
//! The signed-in person's own profile lives in `account`; signing in lives in `auth`.

mod user_admin;
mod user_entry;

pub use user_admin::UserAdmin;
pub use user_entry::UserEntry;
