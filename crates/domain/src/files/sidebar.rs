use async_trait::async_trait;

use super::RelativePath;
use crate::DomainError;

/// The folders pinned in the Files sidebar, in order. Shared by every device.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct SidebarPlaces(Vec<RelativePath>);

impl SidebarPlaces {
    /// More would not fit a sidebar and only bloats the settings.
    pub const MAX: usize = 32;

    /// Checks the count and drops nothing silently: a repeated folder is refused.
    pub fn new(places: Vec<RelativePath>) -> Result<Self, DomainError> {
        if places.len() > Self::MAX {
            return Err(DomainError::Invalid(format!(
                "the sidebar holds at most {} folders",
                Self::MAX
            )));
        }
        for (i, place) in places.iter().enumerate() {
            if places[..i].contains(place) {
                return Err(DomainError::Invalid(format!("{place} is in the sidebar twice")));
            }
        }
        Ok(Self(places))
    }

    pub fn as_slice(&self) -> &[RelativePath] {
        &self.0
    }
}

/// Port: where the sidebar is kept.
#[async_trait]
pub trait SidebarStore: Send + Sync {
    /// `None` until the person changes the sidebar for the first time (the UI shows its defaults).
    async fn load(&self) -> Result<Option<SidebarPlaces>, DomainError>;
    async fn save(&self, places: &SidebarPlaces) -> Result<(), DomainError>;
}

#[cfg(test)]
mod tests {
    use super::*;

    fn paths(raw: &[&str]) -> Vec<RelativePath> {
        raw.iter().map(|p| RelativePath::parse(p).unwrap()).collect()
    }

    #[test]
    fn keeps_order() {
        let places = SidebarPlaces::new(paths(&["Media", "", "Documents/Work"])).unwrap();
        assert_eq!(
            places.as_slice(),
            paths(&["Media", "", "Documents/Work"]).as_slice()
        );
    }

    #[test]
    fn refuses_repeats_and_too_many() {
        assert!(SidebarPlaces::new(paths(&["Media", "Media"])).is_err());
        let many: Vec<String> = (0..=SidebarPlaces::MAX).map(|i| format!("f{i}")).collect();
        let many: Vec<&str> = many.iter().map(String::as_str).collect();
        assert!(SidebarPlaces::new(paths(&many)).is_err());
    }
}
