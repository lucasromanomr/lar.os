/// What the sky is doing, in the few kinds a widget draws an icon for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WeatherCondition {
    Clear,
    PartlyCloudy,
    Cloudy,
    Fog,
    Drizzle,
    Rain,
    Snow,
    Thunderstorm,
}

impl WeatherCondition {
    /// From a WMO weather interpretation code (0 clear … 99 thunderstorm with hail). Codes the
    /// table does not list read as cloudy, the most neutral picture.
    pub fn from_wmo(code: u16) -> Self {
        match code {
            0 | 1 => Self::Clear,
            2 => Self::PartlyCloudy,
            45 | 48 => Self::Fog,
            51..=57 => Self::Drizzle,
            61..=67 | 80..=82 => Self::Rain,
            71..=77 | 85 | 86 => Self::Snow,
            95..=99 => Self::Thunderstorm,
            _ => Self::Cloudy,
        }
    }

    /// Stable name for the API and the UI's translation keys.
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Clear => "clear",
            Self::PartlyCloudy => "partlyCloudy",
            Self::Cloudy => "cloudy",
            Self::Fog => "fog",
            Self::Drizzle => "drizzle",
            Self::Rain => "rain",
            Self::Snow => "snow",
            Self::Thunderstorm => "thunderstorm",
        }
    }
}

#[cfg(test)]
mod tests {
    use super::WeatherCondition as W;

    #[test]
    fn groups_wmo_codes() {
        let cases = [
            (0, W::Clear),
            (1, W::Clear),
            (2, W::PartlyCloudy),
            (3, W::Cloudy),
            (48, W::Fog),
            (53, W::Drizzle),
            (63, W::Rain),
            (81, W::Rain),
            (75, W::Snow),
            (86, W::Snow),
            (95, W::Thunderstorm),
            (99, W::Thunderstorm),
            (42, W::Cloudy),
        ];
        for (code, condition) in cases {
            assert_eq!(W::from_wmo(code), condition, "code {code}");
        }
        assert_eq!(W::PartlyCloudy.as_str(), "partlyCloudy");
    }
}
