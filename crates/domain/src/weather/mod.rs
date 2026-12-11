//! Weather for the desktop and home screen widget: the conditions now, the next hours and
//! the next days at a place the user picks, and the search that finds such places.

mod coordinates;
mod forecast;
mod place;
mod weather_condition;
mod weather_source;

pub use coordinates::Coordinates;
pub use forecast::{CurrentWeather, DayForecast, Forecast, HourForecast};
pub use place::{Place, PlaceQuery};
pub use weather_condition::WeatherCondition;
pub use weather_source::WeatherSource;
