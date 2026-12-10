//! Colour tags on files and folders, as in Finder: a few fixed colours, any number per item.

use async_trait::async_trait;

use super::{RelativePath, SearchResult};
use crate::DomainError;

/// One of the tag colours, in the order the UI shows them.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum TagColor {
    Red,
    Orange,
    Yellow,
    Green,
    Blue,
    Purple,
    Gray,
}

impl TagColor {
    /// Every colour, in display order.
    pub const ALL: [Self; 7] = [
        Self::Red,
        Self::Orange,
        Self::Yellow,
        Self::Green,
        Self::Blue,
        Self::Purple,
        Self::Gray,
    ];

    /// The wire and storage name (`red`, `orange`, ...).
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Red => "red",
            Self::Orange => "orange",
            Self::Yellow => "yellow",
            Self::Green => "green",
            Self::Blue => "blue",
            Self::Purple => "purple",
            Self::Gray => "gray",
        }
    }

    /// Parses a wire name.
    pub fn parse(raw: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|c| c.as_str() == raw)
    }
}

/// The tags of one item: sorted, without repeats; empty means untagged.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Tags(Vec<TagColor>);

impl Tags {
    /// Builds the set from colours in any order, dropping repeats.
    pub fn new(colors: impl IntoIterator<Item = TagColor>) -> Self {
        let mut colors: Vec<TagColor> = colors.into_iter().collect();
        colors.sort_unstable();
        colors.dedup();
        Self(colors)
    }

    /// Parses wire names; an unknown colour is `Invalid`.
    pub fn parse<'a>(names: impl IntoIterator<Item = &'a str>) -> Result<Self, DomainError> {
        names
            .into_iter()
            .map(|n| {
                TagColor::parse(n).ok_or_else(|| DomainError::Invalid(format!("unknown tag colour {n}")))
            })
            .collect::<Result<Vec<_>, _>>()
            .map(Self::new)
    }

    /// Reads the stored form (`red,blue`), skipping unknown names a newer version may have written.
    pub fn from_stored(text: &str) -> Self {
        Self::new(text.split(',').filter_map(|n| TagColor::parse(n.trim())))
    }

    /// The stored form, `red,blue`.
    pub fn to_stored(&self) -> String {
        self.0.iter().map(|c| c.as_str()).collect::<Vec<_>>().join(",")
    }

    pub fn colors(&self) -> &[TagColor] {
        &self.0
    }

    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    pub fn contains(&self, color: TagColor) -> bool {
        self.0.contains(&color)
    }
}

/// Port: tags kept with the items themselves, so moves, renames and the Trash keep them.
#[async_trait]
pub trait TagStore: Send + Sync {
    /// Names of the tagged items directly inside `dir`, with their tags.
    async fn tags_in(&self, dir: &RelativePath) -> Result<Vec<(String, Tags)>, DomainError>;
    /// Replaces the tags of one item; empty tags remove them.
    async fn set(&self, path: &RelativePath, tags: &Tags) -> Result<(), DomainError>;
    /// Items below `dir` that carry `color`, nearest first, with the search limits.
    async fn tagged(&self, dir: &RelativePath, color: TagColor) -> Result<SearchResult, DomainError>;
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keeps_tags_sorted_and_unique() {
        let tags = Tags::parse(["blue", "red", "blue"]).unwrap();
        assert_eq!(tags.to_stored(), "red,blue");
        assert_eq!(Tags::from_stored("blue, pink,red"), tags);
        assert!(Tags::parse(["pink"]).is_err());
        assert!(Tags::from_stored("").is_empty());
    }
}
