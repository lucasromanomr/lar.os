use crate::DomainError;

/// The desktop picture: one shipped with the interface, by id, or the one the user uploaded.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Wallpaper {
    Builtin(String),
    Custom,
}

impl Wallpaper {
    pub const MAX_ID_LEN: usize = 32;

    /// A built-in wallpaper id: lowercase letters, digits and inner dashes, up to 32 characters.
    /// The server only checks the shape; the interface owns the list of pictures.
    pub fn builtin(id: &str) -> Result<Self, DomainError> {
        let shape_ok = !id.is_empty()
            && id.len() <= Self::MAX_ID_LEN
            && !id.starts_with('-')
            && !id.ends_with('-')
            && id
                .bytes()
                .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-');
        if !shape_ok {
            return Err(DomainError::Invalid(format!(
                "{id:?} is not a valid wallpaper id"
            )));
        }
        Ok(Self::Builtin(id.to_owned()))
    }
}

impl Default for Wallpaper {
    fn default() -> Self {
        Self::Builtin("default".to_owned())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn builtin_ids_are_slugs() {
        for ok in ["default", "dunes-2", "a", "0"] {
            assert_eq!(Wallpaper::builtin(ok).unwrap(), Wallpaper::Builtin(ok.into()));
        }
        for bad in ["", "Default", "-a", "a-", "a_b", "a/b", "../x", "a b", "é"] {
            assert!(Wallpaper::builtin(bad).is_err(), "{bad:?}");
        }
        assert!(Wallpaper::builtin(&"a".repeat(33)).is_err());
        assert_eq!(Wallpaper::default(), Wallpaper::Builtin("default".into()));
    }
}
