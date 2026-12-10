/// A search typed by the user, folded so `Café`, `cafe` and `CAFÉ` match the same apps.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SearchText(String);

impl SearchText {
    /// `None` for a blank search, which means "everything".
    pub fn new(raw: &str) -> Option<Self> {
        let folded = fold(raw.trim());
        (!folded.is_empty()).then_some(Self(folded))
    }

    /// Whether `text` contains this search, ignoring case and simple accents.
    pub fn found_in(&self, text: &str) -> bool {
        fold(text).contains(&self.0)
    }
}

/// Lowercases and drops the accents of Latin letters common in Portuguese,
/// Spanish, French and German.
pub fn fold(text: &str) -> String {
    text.chars()
        .flat_map(char::to_lowercase)
        .map(|c| match c {
            'à' | 'á' | 'â' | 'ã' | 'ä' | 'å' => 'a',
            'ç' => 'c',
            'è' | 'é' | 'ê' | 'ë' => 'e',
            'ì' | 'í' | 'î' | 'ï' => 'i',
            'ñ' => 'n',
            'ò' | 'ó' | 'ô' | 'õ' | 'ö' => 'o',
            'ù' | 'ú' | 'û' | 'ü' => 'u',
            'ý' | 'ÿ' => 'y',
            other => other,
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn blank_search_is_none() {
        assert_eq!(SearchText::new("   "), None);
    }

    #[test]
    fn ignores_case_and_accents() {
        let q = SearchText::new(" Música ").unwrap();
        assert!(q.found_in("Servidor de MUSICA"));
        assert!(q.found_in("músicas"));
        assert!(!q.found_in("vídeo"));
        assert!(SearchText::new("cafe").unwrap().found_in("Café"));
    }
}
