use crate::DomainError;

/// A point on Earth, rounded to two decimals (about a kilometre): plenty for weather, and the
/// server never sends a more precise location than that to the weather service.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Coordinates {
    latitude: f64,
    longitude: f64,
}

impl Coordinates {
    /// Checks the ranges (−90…90, −180…180) and rounds both values to two decimals.
    pub fn new(latitude: f64, longitude: f64) -> Result<Self, DomainError> {
        let valid = latitude.is_finite()
            && longitude.is_finite()
            && latitude.abs() <= 90.0
            && longitude.abs() <= 180.0;
        if !valid {
            return Err(DomainError::invalid(
                "weather_bad_coordinates",
                "latitude or longitude out of range",
            ));
        }
        let round = |v: f64| (v * 100.0).round() / 100.0;
        Ok(Self {
            latitude: round(latitude),
            longitude: round(longitude),
        })
    }

    pub fn latitude(&self) -> f64 {
        self.latitude
    }

    pub fn longitude(&self) -> f64 {
        self.longitude
    }

    /// The same point as whole hundredths, usable as a map key.
    pub fn key(&self) -> (i32, i32) {
        // In range by construction: at most ±18 000.
        #[allow(clippy::cast_possible_truncation)]
        let hundredths = |v: f64| (v * 100.0).round() as i32;
        (hundredths(self.latitude), hundredths(self.longitude))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rounds_to_two_decimals() {
        let at = Coordinates::new(-23.550_52, -46.633_31).unwrap();
        assert_eq!((at.latitude(), at.longitude()), (-23.55, -46.63));
        assert_eq!(at.key(), (-2355, -4663));
    }

    #[test]
    fn rejects_points_off_the_map() {
        for (lat, lon) in [(91.0, 0.0), (0.0, -180.5), (f64::NAN, 0.0), (0.0, f64::INFINITY)] {
            assert_eq!(
                Coordinates::new(lat, lon).unwrap_err().code(),
                Some("weather_bad_coordinates")
            );
        }
        assert!(Coordinates::new(-90.0, 180.0).is_ok());
    }
}
