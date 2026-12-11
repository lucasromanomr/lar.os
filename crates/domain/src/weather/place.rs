use super::Coordinates;
use crate::DomainError;

/// A town or city found by name.
#[derive(Debug, Clone, PartialEq)]
pub struct Place {
    pub name: String,
    /// State or province, when known.
    pub region: Option<String>,
    pub country: Option<String>,
    pub coordinates: Coordinates,
}

/// Text typed to find a place: trimmed, 2 to 60 characters.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PlaceQuery(String);

impl PlaceQuery {
    pub fn parse(raw: &str) -> Result<Self, DomainError> {
        let text = raw.trim();
        let length = text.chars().count();
        if !(2..=60).contains(&length) {
            return Err(DomainError::invalid(
                "weather_bad_query",
                "a place name has 2 to 60 characters",
            ));
        }
        Ok(Self(text.to_owned()))
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

#[cfg(test)]
mod tests {
    use super::PlaceQuery;

    #[test]
    fn trims_and_bounds_the_text() {
        assert_eq!(PlaceQuery::parse("  Campinas ").unwrap().as_str(), "Campinas");
        assert!(PlaceQuery::parse(" a ").is_err());
        assert!(PlaceQuery::parse(&"x".repeat(61)).is_err());
        assert!(PlaceQuery::parse("São").is_ok());
    }
}
