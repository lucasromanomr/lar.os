//! Fixed lists of options, each spelled on the wire and in the database the same way.

use crate::DomainError;

/// An enum whose values are a fixed set of words: `parse` refuses anything else.
/// The first variant is the default.
macro_rules! choice {
    ($(#[$doc:meta])* $name:ident, $what:literal, { $default:ident => $dword:literal $(, $variant:ident => $word:literal)+ $(,)? }) => {
        $(#[$doc])*
        #[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
        pub enum $name {
            #[default]
            $default,
            $($variant),+
        }

        impl $name {
            pub const ALL: &[Self] = &[Self::$default, $(Self::$variant),+];

            pub fn as_str(self) -> &'static str {
                match self {
                    Self::$default => $dword,
                    $(Self::$variant => $word),+
                }
            }

            pub fn parse(raw: &str) -> Result<Self, DomainError> {
                Self::ALL.iter().copied().find(|v| v.as_str() == raw).ok_or_else(|| {
                    let words: Vec<&str> = Self::ALL.iter().map(|v| v.as_str()).collect();
                    DomainError::Invalid(format!("{} must be one of: {}", $what, words.join(", ")))
                })
            }
        }
    };
}

choice!(
    /// Language of the interface.
    Language, "language", { PtBr => "pt-BR", En => "en" }
);
choice!(
    /// Light, dark, or following the device.
    Theme, "theme", { Auto => "auto", Light => "light", Dark => "dark" }
);
choice!(
    /// Highlight color of buttons, selections and focus rings.
    Accent, "accent", {
        Blue => "blue", Purple => "purple", Pink => "pink", Red => "red",
        Orange => "orange", Yellow => "yellow", Green => "green", Graphite => "graphite",
    }
);
choice!(
    /// Which releases the updater follows (the updater itself comes later).
    UpdateChannel, "update channel", { Stable => "stable", Beta => "beta" }
);

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_value_round_trips() {
        for v in Language::ALL {
            assert_eq!(Language::parse(v.as_str()).ok(), Some(*v));
        }
        for v in Theme::ALL {
            assert_eq!(Theme::parse(v.as_str()).ok(), Some(*v));
        }
        for v in Accent::ALL {
            assert_eq!(Accent::parse(v.as_str()).ok(), Some(*v));
        }
        for v in UpdateChannel::ALL {
            assert_eq!(UpdateChannel::parse(v.as_str()).ok(), Some(*v));
        }
        assert_eq!(Accent::ALL.len(), 8);
    }

    #[test]
    fn defaults() {
        assert_eq!(Language::default().as_str(), "pt-BR");
        assert_eq!(Theme::default(), Theme::Auto);
        assert_eq!(Accent::default(), Accent::Blue);
        assert_eq!(UpdateChannel::default(), UpdateChannel::Stable);
    }

    #[test]
    fn unknown_words_are_refused() {
        for bad in ["", "pt-br", "PT-BR", "es", " en"] {
            assert!(Language::parse(bad).is_err(), "{bad}");
        }
        assert!(Theme::parse("Dark").is_err());
        assert!(Accent::parse("cyan").is_err());
        assert!(UpdateChannel::parse("nightly").is_err());
        let Err(DomainError::Invalid(msg)) = Theme::parse("x") else {
            panic!("expected Invalid");
        };
        assert_eq!(msg, "theme must be one of: auto, light, dark");
    }
}
