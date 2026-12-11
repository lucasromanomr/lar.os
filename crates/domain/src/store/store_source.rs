//! Where the store's apps come from: the built-in CasaOS catalog and the
//! outside stores the user adds by address.

use std::fmt;

use crate::DomainError;

/// Short name of a source: `[a-z0-9]`, 1 to 16 characters. Apps of outside
/// sources get it as their id prefix (`bigbear-jellyfin`), so it can never
/// carry a dash or anything an app id refuses.
#[derive(Debug, Clone, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct SourceId(String);

impl SourceId {
    pub const MAX_LEN: usize = 16;

    pub fn parse(raw: &str) -> Result<Self, DomainError> {
        let ok = !raw.is_empty()
            && raw.len() <= Self::MAX_LEN
            && raw.bytes().all(|b| b.is_ascii_lowercase() || b.is_ascii_digit());
        if !ok {
            return Err(DomainError::invalid(
                "store_source_id_invalid",
                "source id must be 1-16 lowercase letters or digits",
            ));
        }
        Ok(Self(raw.to_owned()))
    }

    /// A new id from the name the user gave (`Big Bear` → `bigbear`), with a
    /// number added while it is `taken` (`bigbear2`). Names without a letter or
    /// digit become `store`.
    pub fn from_name(name: &str, taken: &[SourceId]) -> Self {
        let mut base: String = name
            .chars()
            .filter(char::is_ascii_alphanumeric)
            .map(|c| c.to_ascii_lowercase())
            .take(Self::MAX_LEN - 2)
            .collect();
        if base.is_empty() {
            base = "store".into();
        }
        let free = |s: &str| !taken.iter().any(|t| t.0 == s);
        if free(&base) {
            return Self(base);
        }
        // shortcut: up to 99 sources sharing a name; past that the last number repeats and adding fails.
        let n = (2..100).find(|n| free(&format!("{base}{n}"))).unwrap_or(99);
        Self(format!("{base}{n}"))
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl fmt::Display for SourceId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

/// The layout of a source's archive, which says how it is read.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SourceKind {
    /// CasaOS / ZimaOS store: `Apps/<Name>/docker-compose.yml` with `x-casaos`.
    Casaos,
    /// umbrelOS community store: `<app-id>/umbrel-app.yml` next to its `docker-compose.yml`.
    Umbrel,
    /// Runtipi store: `apps/<id>/config.json` next to a dynamic `docker-compose.json`.
    Runtipi,
}

impl SourceKind {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Casaos => "casaos",
            Self::Umbrel => "umbrel",
            Self::Runtipi => "runtipi",
        }
    }

    pub fn parse(raw: &str) -> Result<Self, DomainError> {
        match raw {
            "casaos" => Ok(Self::Casaos),
            "umbrel" => Ok(Self::Umbrel),
            "runtipi" => Ok(Self::Runtipi),
            other => Err(DomainError::invalid(
                "store_source_kind_invalid",
                format!("unknown source kind {other}"),
            )),
        }
    }
}

/// Address of a source's archive: `https://` only, since whoever can change
/// the archive on the way decides what the store offers to install. Plain
/// `http://` is accepted for this machine only (a local mirror, tests).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SourceUrl(String);

impl SourceUrl {
    pub const MAX_LEN: usize = 2048;

    pub fn parse(raw: &str) -> Result<Self, DomainError> {
        let raw = raw.trim();
        let (rest, secure) = match raw.strip_prefix("https://") {
            Some(rest) => (rest, true),
            None => (raw.strip_prefix("http://").unwrap_or_default(), false),
        };
        let host = rest.split(['/', '?', '#']).next().unwrap_or_default();
        let local = |h: &str| {
            ["localhost", "127.0.0.1", "[::1]"].contains(&h.rsplit_once(':').map_or(h, |(name, _)| name))
        };
        let ok = !host.is_empty()
            && (secure || local(host))
            && raw.len() <= Self::MAX_LEN
            && !host.contains('@')
            && !raw.chars().any(|c| c.is_whitespace() || c.is_control());
        if !ok {
            return Err(DomainError::invalid(
                "store_source_url_invalid",
                "the source address must be an https:// link to a .zip or .tar.gz",
            ));
        }
        Ok(Self(raw.to_owned()))
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

/// One place the store reads apps from.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StoreSource {
    pub id: SourceId,
    /// Name shown to the user (`Big Bear`).
    pub name: String,
    pub url: SourceUrl,
    pub kind: SourceKind,
    /// Disabled sources keep their saved catalog but list no app.
    pub enabled: bool,
    /// The catalog LarOS ships with (`LAR_STORE_URL`): it can be turned off but
    /// not removed, and its apps keep their ids unprefixed.
    pub builtin: bool,
}

impl StoreSource {
    pub const NAME_MAX_LEN: usize = 40;

    /// Checks the name a user typed: trimmed, 1 to 40 characters.
    pub fn name(raw: &str) -> Result<String, DomainError> {
        let name = raw.trim();
        if name.is_empty() || name.chars().count() > Self::NAME_MAX_LEN || name.chars().any(char::is_control)
        {
            return Err(DomainError::invalid(
                "store_source_name_invalid",
                "source name must be 1-40 characters",
            )
            .with("max", Self::NAME_MAX_LEN));
        }
        Ok(name.to_owned())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn id(s: &str) -> SourceId {
        SourceId::parse(s).unwrap()
    }

    #[test]
    fn ids_are_short_lowercase_words() {
        assert!(SourceId::parse("bigbear").is_ok());
        for bad in ["", "big-bear", "Big", "a".repeat(17).as_str(), "x/y"] {
            assert!(SourceId::parse(bad).is_err(), "{bad}");
        }
    }

    #[test]
    fn ids_come_from_names_and_avoid_taken_ones() {
        assert_eq!(
            SourceId::from_name("Big Bear CasaOS", &[]).as_str(),
            "bigbearcasaos"
        );
        assert_eq!(
            SourceId::from_name("Big Bear", &[id("bigbear")]).as_str(),
            "bigbear2"
        );
        assert_eq!(
            SourceId::from_name("Big Bear", &[id("bigbear"), id("bigbear2")]).as_str(),
            "bigbear3"
        );
        assert_eq!(SourceId::from_name("Lojinha ★", &[]).as_str(), "lojinha");
        assert_eq!(SourceId::from_name("★★", &[]).as_str(), "store");
        assert_eq!(SourceId::from_name(&"x".repeat(40), &[]).as_str().len(), 14);
    }

    #[test]
    fn urls_must_be_https_with_a_host() {
        assert!(SourceUrl::parse(" https://example.com/store.zip ").is_ok());
        assert!(SourceUrl::parse("http://127.0.0.1:8080/store.zip").is_ok());
        assert!(SourceUrl::parse("http://localhost/store.zip").is_ok());
        for bad in [
            "http://example.com/a.zip",
            "https://",
            "https:///a.zip",
            "ftp://x/a.zip",
            "https://user@evil/a.zip",
            "https://a.com/a b.zip",
            "file:///etc/passwd",
        ] {
            let err = SourceUrl::parse(bad).unwrap_err();
            assert_eq!(err.code(), Some("store_source_url_invalid"), "{bad}");
        }
    }

    #[test]
    fn names_are_trimmed_and_bounded() {
        assert_eq!(StoreSource::name("  Big Bear ").unwrap(), "Big Bear");
        assert!(StoreSource::name("   ").is_err());
        assert!(StoreSource::name(&"x".repeat(41)).is_err());
    }

    #[test]
    fn kinds_round_trip() {
        assert_eq!(SourceKind::parse("casaos").unwrap(), SourceKind::Casaos);
        assert_eq!(SourceKind::Casaos.as_str(), "casaos");
        assert_eq!(SourceKind::parse("umbrel").unwrap(), SourceKind::Umbrel);
        assert_eq!(SourceKind::Umbrel.as_str(), "umbrel");
        assert_eq!(SourceKind::parse("runtipi").unwrap(), SourceKind::Runtipi);
        assert!(SourceKind::parse("yunohost").is_err());
    }
}
