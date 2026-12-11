//! The name libvirt knows a machine by.

use std::fmt;

use crate::DomainError;

/// A machine's name: 1 to 48 ASCII letters, digits, `-`, `_` or `.`, starting
/// with a letter or digit. Narrower than libvirt allows, so the name is safe
/// in a file name, a URL path and a command argument without quoting.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct VmName(String);

impl VmName {
    /// Longest name accepted.
    pub const MAX_LEN: usize = 48;

    /// Checks `raw` against the naming rule (`vm_name_invalid`).
    pub fn parse(raw: &str) -> Result<Self, DomainError> {
        let ok_char = |c: char| c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '.');
        let starts_well = raw.chars().next().is_some_and(|c| c.is_ascii_alphanumeric());
        if raw.len() > Self::MAX_LEN || !starts_well || !raw.chars().all(ok_char) {
            return Err(DomainError::invalid(
                "vm_name_invalid",
                format!("{raw:?} is not a valid machine name"),
            )
            .with("max", Self::MAX_LEN));
        }
        Ok(Self(raw.to_owned()))
    }

    /// The name as text.
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl fmt::Display for VmName {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;

    #[test]
    fn accepts_plain_names() {
        for ok in ["haos", "Home-Assistant_2.0", "w11", "a"] {
            assert_eq!(VmName::parse(ok).unwrap().as_str(), ok);
        }
    }

    #[test]
    fn refuses_names_that_need_quoting_or_escape_a_folder() {
        for bad in [
            "",
            "-x",
            ".hidden",
            "../etc",
            "a b",
            "a/b",
            "ação",
            &"x".repeat(49),
        ] {
            let e = VmName::parse(bad).unwrap_err();
            assert_eq!(e.code(), Some("vm_name_invalid"), "{bad:?}");
        }
    }
}
