//! Bounded Cloudflare names for display.

/// A Cloudflare label with control characters removed and at most 128 characters.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CloudflareDisplayName(String);

impl CloudflareDisplayName {
    /// Cleans a provider label and treats a blank result as unknown.
    pub fn new(raw: &str) -> Option<Self> {
        let mut name: String = raw
            .chars()
            .filter(|ch| !ch.is_control())
            .skip_while(|ch| ch.is_whitespace())
            .take(128)
            .collect();
        name.truncate(name.trim_end().len());
        (!name.is_empty()).then_some(Self(name))
    }

    /// Returns the cleaned label for storage or display.
    pub fn as_str(&self) -> &str {
        &self.0
    }

    /// Moves the cleaned text out of the value.
    pub fn into_string(self) -> String {
        self.0
    }
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]

    use super::*;

    #[test]
    fn cleans_and_bounds_unicode_names() {
        assert!(CloudflareDisplayName::new(" \n\u{007f}\t ").is_none());
        assert_eq!(
            CloudflareDisplayName::new("  São\n Paulo\u{0085}  ")
                .unwrap()
                .as_str(),
            "São Paulo"
        );
        let raw = format!("  {}\u{0000}end", "é".repeat(130));
        assert_eq!(
            CloudflareDisplayName::new(&raw).unwrap().into_string(),
            "é".repeat(128)
        );
    }
}
