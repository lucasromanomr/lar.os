use crate::DomainError;

/// What a user may do. Administrators run the server; members use what they are given.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Role {
    /// Every setting, app and folder, and the other accounts.
    Admin,
    /// Their own account and what an administrator shares with them.
    Member,
}

impl Role {
    /// The stored and wire name: `admin` or `member`.
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Admin => "admin",
            Self::Member => "member",
        }
    }

    /// Reads a stored or requested role.
    pub fn parse(raw: &str) -> Result<Self, DomainError> {
        match raw {
            "admin" => Ok(Self::Admin),
            "member" => Ok(Self::Member),
            other => Err(DomainError::Invalid(format!("unknown role {other:?}"))),
        }
    }

    /// Whether this role runs the server.
    pub fn is_admin(self) -> bool {
        self == Self::Admin
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn round_trips() {
        for role in [Role::Admin, Role::Member] {
            assert_eq!(Role::parse(role.as_str()).unwrap(), role);
        }
        assert!(Role::parse("root").is_err());
        assert!(Role::Admin.is_admin() && !Role::Member.is_admin());
    }
}
