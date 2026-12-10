use crate::DomainError;
use crate::auth::Username;

/// System accounts that must never get a share password.
const SYSTEM_ACCOUNTS: [&str; 3] = ["root", "nobody", "daemon"];

/// Checks that a LarOS username can also be a Samba (and Unix) account name:
/// it must start with a letter or digit (a leading `-` or `.` would read as an
/// option or a hidden name to the system tools) and must not be a system account.
pub fn ensure_smb_user(user: &Username) -> Result<(), DomainError> {
    let name = user.as_str();
    if !name.starts_with(|c: char| c.is_ascii_alphanumeric()) {
        return Err(DomainError::Invalid(format!(
            "{name} cannot be used for file sharing: it must start with a letter or digit"
        )));
    }
    if SYSTEM_ACCOUNTS.contains(&name) {
        return Err(DomainError::Invalid(format!(
            "{name} is a system account and cannot be used for file sharing"
        )));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn check(name: &str) -> Result<(), DomainError> {
        ensure_smb_user(&Username::parse(name).unwrap())
    }

    #[test]
    fn accepts_ordinary_names() {
        assert!(check("lucas").is_ok());
        assert!(check("ana.maria").is_ok());
        assert!(check("1user").is_ok());
    }

    #[test]
    fn refuses_option_like_hidden_and_system_names() {
        for bad in ["-rf", ".hidden", "_x1", "root", "nobody"] {
            assert!(check(bad).is_err(), "{bad}");
        }
    }
}
