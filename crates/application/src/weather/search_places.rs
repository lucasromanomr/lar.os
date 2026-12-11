use std::sync::Arc;

use lar_domain::DomainError;
use lar_domain::weather::{Place, PlaceQuery, WeatherSource};

/// Use case: towns and cities whose name matches what the user typed.
#[derive(Clone)]
pub struct SearchPlaces {
    source: Arc<dyn WeatherSource>,
}

impl std::fmt::Debug for SearchPlaces {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("SearchPlaces").finish_non_exhaustive()
    }
}

impl SearchPlaces {
    pub fn new(source: Arc<dyn WeatherSource>) -> Self {
        Self { source }
    }

    /// Checks the text and asks for names in `language`; anything but Portuguese asks for English.
    pub async fn execute(&self, query: &str, language: &str) -> Result<Vec<Place>, DomainError> {
        let query = PlaceQuery::parse(query)?;
        let language = if language.starts_with("pt") { "pt" } else { "en" };
        self.source.search(&query, language).await
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::weather::fakes::FakeWeather;

    #[tokio::test]
    async fn searches_in_a_known_language() {
        let source = Arc::new(FakeWeather::default());
        let search = SearchPlaces::new(source.clone());
        assert_eq!(
            search.execute(" Campinas ", "pt-BR").await.unwrap()[0].name,
            "Campinas"
        );
        search.execute("Lisbon", "fr; DROP").await.unwrap();
        assert_eq!(*source.asked.lock().unwrap(), ["Campinas:pt", "Lisbon:en"]);
    }

    #[tokio::test]
    async fn refuses_text_too_short() {
        let err = SearchPlaces::new(Arc::new(FakeWeather::default()))
            .execute("a", "en")
            .await
            .unwrap_err();
        assert_eq!(err.code(), Some("weather_bad_query"));
    }
}
