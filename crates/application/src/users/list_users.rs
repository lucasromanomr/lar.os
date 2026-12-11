use std::sync::Arc;

use lar_domain::DomainError;
use lar_domain::users::{UserAdmin, UserEntry};

/// Use case: every account of the server, oldest first.
#[derive(Clone)]
pub struct ListUsers {
    users: Arc<dyn UserAdmin>,
}

impl std::fmt::Debug for ListUsers {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("ListUsers").finish_non_exhaustive()
    }
}

impl ListUsers {
    pub fn new(users: Arc<dyn UserAdmin>) -> Self {
        Self { users }
    }

    pub async fn execute(&self) -> Result<Vec<UserEntry>, DomainError> {
        self.users.list().await
    }
}
