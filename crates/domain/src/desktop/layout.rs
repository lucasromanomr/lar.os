use std::collections::HashSet;
use std::fmt;

use crate::DomainError;

/// Most icons a layout may hold.
pub const MAX_ITEMS: usize = 500;
/// Largest x or y, in CSS pixels; far beyond any screen.
pub const MAX_COORDINATE: u32 = 20_000;
const MAX_ID_LEN: usize = 96;

/// What an icon stands for, such as `app:jellyfin` or `link:3`: 1 to 96 ASCII letters,
/// digits and `-_:.`. The server does not check that the thing exists; the interface drops
/// positions of icons it no longer shows.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct DesktopItemId(String);

impl DesktopItemId {
    pub fn parse(raw: &str) -> Result<Self, DomainError> {
        let ok = !raw.is_empty()
            && raw.len() <= MAX_ID_LEN
            && raw
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_' | b':' | b'.'));
        if ok {
            Ok(Self(raw.to_owned()))
        } else {
            Err(DomainError::Invalid(
                "desktop item ids are 1 to 96 letters, digits or -_:.".into(),
            ))
        }
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl fmt::Display for DesktopItemId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

/// One icon's place: its top-left corner in CSS pixels from the desktop's top-left.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DesktopItem {
    pub id: DesktopItemId,
    pub x: u32,
    pub y: u32,
}

impl DesktopItem {
    pub fn new(id: DesktopItemId, x: u32, y: u32) -> Result<Self, DomainError> {
        if x > MAX_COORDINATE || y > MAX_COORDINATE {
            return Err(DomainError::Invalid(format!(
                "desktop positions go up to {MAX_COORDINATE}"
            )));
        }
        Ok(Self { id, x, y })
    }
}

/// Every placed icon, each id at most once.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct DesktopLayout(Vec<DesktopItem>);

impl DesktopLayout {
    pub fn new(items: Vec<DesktopItem>) -> Result<Self, DomainError> {
        if items.len() > MAX_ITEMS {
            return Err(DomainError::Invalid(format!(
                "a desktop holds at most {MAX_ITEMS} icons"
            )));
        }
        let mut seen = HashSet::new();
        if !items.iter().all(|item| seen.insert(&item.id)) {
            return Err(DomainError::Invalid("each desktop icon appears once".into()));
        }
        Ok(Self(items))
    }

    pub fn items(&self) -> &[DesktopItem] {
        &self.0
    }

    pub fn into_items(self) -> Vec<DesktopItem> {
        self.0
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;

    fn item(id: &str, x: u32, y: u32) -> DesktopItem {
        DesktopItem::new(DesktopItemId::parse(id).unwrap(), x, y).unwrap()
    }

    #[test]
    fn ids_are_short_and_plain() {
        for good in ["app:jellyfin", "link:3", "files", "a.b-c_d"] {
            assert!(DesktopItemId::parse(good).is_ok(), "{good}");
        }
        let long = "a".repeat(97);
        for bad in ["", "app/../x", "app jelly", "ícone", "<script>", long.as_str()] {
            assert!(DesktopItemId::parse(bad).is_err(), "{bad}");
        }
    }

    #[test]
    fn positions_stay_in_range() {
        let id = DesktopItemId::parse("x").unwrap();
        assert!(DesktopItem::new(id.clone(), MAX_COORDINATE, 0).is_ok());
        assert!(DesktopItem::new(id, 0, MAX_COORDINATE + 1).is_err());
    }

    #[test]
    fn a_layout_has_unique_ids_and_a_limit() {
        assert!(DesktopLayout::new(vec![item("a", 0, 0), item("b", 1, 1)]).is_ok());
        assert!(DesktopLayout::new(vec![item("a", 0, 0), item("a", 1, 1)]).is_err());
        let many = (0..=MAX_ITEMS).map(|i| item(&format!("i{i}"), 0, 0)).collect();
        assert!(DesktopLayout::new(many).is_err());
    }
}
