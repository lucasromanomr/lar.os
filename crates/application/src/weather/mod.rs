//! Use cases of the weather widget: the forecast at a place and the search for places.

#[cfg(test)]
mod fakes;
mod get_forecast;
mod search_places;

pub use get_forecast::GetForecast;
pub use search_places::SearchPlaces;
