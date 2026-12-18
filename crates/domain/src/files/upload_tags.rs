//! Exact, per-directory colour rules for fully received files.

use async_trait::async_trait;

use super::{FileName, HOMES_FOLDER, RelativePath, TagColor};
use crate::DomainError;

/// The personal namespace allowed to store and use rules on this folder.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum UploadTagScope {
    /// The whole Files tree excluding the members' homes.
    Owner,
    /// An individual home, already restricted by Files.
    Member(i64),
}

impl UploadTagScope {
    /// An administrator browsing Users must not apply owner rules in a member's home.
    pub fn allows(self, dir: &RelativePath) -> bool {
        self != Self::Owner || dir.as_str().split('/').next() != Some(HOMES_FOLDER)
    }
}

/// Validated extension to colour mapping, kept in the editor's display order.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct UploadTagRules(Vec<(String, TagColor)>);

impl UploadTagRules {
    /// Validation is shared between saved rules and dry runs.
    pub fn parse<'a>(items: impl IntoIterator<Item = (&'a str, &'a str)>) -> Result<Self, DomainError> {
        let mut rules = Self::default();
        for (extension, color) in items {
            let ext = extension.trim();
            let ext = ext.strip_prefix('.').unwrap_or(ext).to_ascii_lowercase();
            if rules.0.len() >= 16
                || !(1..=16).contains(&ext.len())
                || !ext.bytes().all(|b| b.is_ascii_alphanumeric())
                || rules.0.iter().any(|(old, _)| *old == ext)
            {
                return Err(DomainError::Invalid(
                    "invalid or repeated upload extension".into(),
                ));
            }
            let color = TagColor::parse(color)
                .ok_or_else(|| DomainError::Invalid("invalid upload tag colour".into()))?;
            rules.0.push((ext, color));
        }
        Ok(rules)
    }

    /// Normalized extensions and their single tag.
    pub fn entries(&self) -> &[(String, TagColor)] {
        &self.0
    }

    /// A leading dot alone is not a file extension.
    pub fn matching(&self, name: &FileName) -> Option<TagColor> {
        let (stem, ext) = name.as_str().rsplit_once('.')?;
        if stem.is_empty() {
            return None;
        }
        self.0
            .iter()
            .find(|(key, _)| key.eq_ignore_ascii_case(ext))
            .map(|(_, color)| *color)
    }
}

/// Rule storage rooted in the caller's own Files view.
#[async_trait]
pub trait UploadTagStore: Send + Sync {
    async fn rules(&self, dir: &RelativePath) -> Result<UploadTagRules, DomainError>;
    async fn replace_rules(&self, dir: &RelativePath, rules: &UploadTagRules) -> Result<(), DomainError>;
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn upload_tags_match_the_final_extension_only() {
        let rules = UploadTagRules::parse([(".PDF", "red"), ("7z", "blue")]).unwrap();
        let matching = |name| rules.matching(&FileName::parse(name).unwrap());
        assert_eq!(matching("bill.2026.pDf"), Some(TagColor::Red));
        assert_eq!(matching(".archive.7Z"), Some(TagColor::Blue));
        for name in [".pdf", "bill.pdf.zip", "pdf", "bill.pdf."] {
            assert_eq!(matching(name), None);
        }
    }

    #[test]
    fn upload_tags_reject_bad_or_duplicate_rules_and_owner_access_to_homes() {
        for ext in ["*", "../pdf", "tar.gz", ".", "a b", "12345678901234567"] {
            assert!(UploadTagRules::parse([(ext, "red")]).is_err());
        }
        assert!(UploadTagRules::parse([("pdf", "unknown")]).is_err());
        assert!(UploadTagRules::parse([("pdf", "red"), (".PDF", "blue")]).is_err());
        let names: Vec<_> = (0..17).map(|i| i.to_string()).collect();
        assert!(UploadTagRules::parse(names.iter().map(|name| (name.as_str(), "red"))).is_err());
        assert!(!UploadTagScope::Owner.allows(&RelativePath::parse("Users/mia").unwrap()));
        assert!(UploadTagScope::Owner.allows(&RelativePath::parse("Users2").unwrap()));
    }
}
