//! Which categories a cleanup covers.

use crate::DomainError;

/// The categories the owner switched on. At least one must be.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct CleanupScope {
    pub images: bool,
    pub volumes: bool,
    pub build_cache: bool,
    pub stopped_containers: bool,
}

impl CleanupScope {
    /// Every category: what the overview measures.
    pub const ALL: Self = Self {
        images: true,
        volumes: true,
        build_cache: true,
        stopped_containers: true,
    };

    /// Unused images only: what the weekly cleanup does.
    pub const IMAGES: Self = Self {
        images: true,
        volumes: false,
        build_cache: false,
        stopped_containers: false,
    };

    /// The scope, or `docker_cleanup_empty` when nothing is switched on.
    pub fn checked(self) -> Result<Self, DomainError> {
        if self == Self::default() {
            return Err(DomainError::invalid(
                "docker_cleanup_empty",
                "choose at least one category to clean",
            ));
        }
        Ok(self)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_empty_scope_is_refused() {
        let e = CleanupScope::default().checked().unwrap_err();
        assert_eq!(e.code(), Some("docker_cleanup_empty"));
        assert_eq!(CleanupScope::IMAGES.checked().unwrap(), CleanupScope::IMAGES);
    }
}
