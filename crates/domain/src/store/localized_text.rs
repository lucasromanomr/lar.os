use std::str::FromStr;

use crate::DomainError;

/// Language the store shows its texts in.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Language {
    #[default]
    PtBr,
    En,
}

impl FromStr for Language {
    type Err = DomainError;

    /// Accepts `pt-BR`, `pt`, `en`, `en-US` and similar, ignoring case and `_` vs `-`.
    fn from_str(s: &str) -> Result<Self, Self::Err> {
        let lower = s.trim().to_ascii_lowercase().replace('_', "-");
        match lower.split('-').next() {
            Some("pt") => Ok(Self::PtBr),
            Some("en") => Ok(Self::En),
            _ => Err(DomainError::Invalid(format!(
                "lang must be \"pt-BR\" or \"en\", got \"{s}\""
            ))),
        }
    }
}

/// A text the catalog gives in English and, sometimes, in Portuguese.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct LocalizedText {
    pub en: String,
    pub pt_br: Option<String>,
}

impl LocalizedText {
    /// Blank Portuguese counts as missing.
    pub fn new(en: impl Into<String>, pt_br: Option<String>) -> Self {
        Self {
            en: en.into(),
            pt_br: pt_br.filter(|t| !t.trim().is_empty()),
        }
    }

    /// The text in `lang`, falling back to English.
    pub fn get(&self, lang: Language) -> &str {
        match (lang, &self.pt_br) {
            (Language::PtBr, Some(pt)) => pt,
            _ => &self.en,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_common_language_tags() {
        for s in ["pt-BR", "pt_br", "PT", "pt-PT"] {
            assert_eq!(s.parse::<Language>().unwrap(), Language::PtBr, "{s}");
        }
        for s in ["en", "en-US", "EN_gb"] {
            assert_eq!(s.parse::<Language>().unwrap(), Language::En, "{s}");
        }
        assert!("de".parse::<Language>().is_err());
    }

    #[test]
    fn falls_back_to_english() {
        let both = LocalizedText::new("Hello", Some("Olá".into()));
        assert_eq!(both.get(Language::PtBr), "Olá");
        assert_eq!(both.get(Language::En), "Hello");
        let en_only = LocalizedText::new("Hello", Some("  ".into()));
        assert_eq!(en_only.pt_br, None);
        assert_eq!(en_only.get(Language::PtBr), "Hello");
    }
}
