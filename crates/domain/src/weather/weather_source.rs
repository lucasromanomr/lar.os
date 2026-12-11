use async_trait::async_trait;

use super::{Coordinates, Forecast, Place, PlaceQuery};
use crate::DomainError;

/// Port: a weather service on the internet.
#[async_trait]
pub trait WeatherSource: Send + Sync {
    /// The forecast at `at`. `Unavailable` when the service can't be reached or refuses.
    async fn forecast(&self, at: Coordinates) -> Result<Forecast, DomainError>;
    /// Places whose name matches `query`, best first, named in `language` (`en`, `pt`) where known.
    async fn search(&self, query: &PlaceQuery, language: &str) -> Result<Vec<Place>, DomainError>;
}
