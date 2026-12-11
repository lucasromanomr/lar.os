use crate::account::Profile;
use crate::auth::Role;

/// One account as administrators see it in the list of users.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UserEntry {
    pub profile: Profile,
    pub role: Role,
}
