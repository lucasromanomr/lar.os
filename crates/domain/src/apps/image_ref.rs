use std::fmt;

/// A Docker image reference split into its parts:
/// `[registry/]path[:tag][@digest]`, e.g. `ghcr.io/immich-app/server:v1@sha256:ab…`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ImageRef {
    /// Everything before the tag: registry and path (`ghcr.io/immich-app/server`).
    pub repository: String,
    pub tag: Option<String>,
    pub digest: Option<String>,
}

/// Hex digits kept by [`short_digest`].
const SHORT_DIGEST_LEN: usize = 8;

/// `sha256:0123456789ab…` → `sha256:01234567`, the form shown to people.
pub fn short_digest(digest: &str) -> String {
    match digest.split_once(':') {
        Some((algo, hex)) => format!("{algo}:{}", hex.get(..SHORT_DIGEST_LEN).unwrap_or(hex)),
        None => digest.get(..SHORT_DIGEST_LEN).unwrap_or(digest).to_owned(),
    }
}

impl ImageRef {
    pub fn parse(image: &str) -> Self {
        let (rest, digest) = match image.split_once('@') {
            Some((rest, digest)) => (rest, Some(digest.to_owned())),
            None => (image, None),
        };
        // A colon after the last slash is a tag; before it, a registry port.
        let last_slash = rest.rfind('/').map_or(0, |i| i + 1);
        let (repository, tag) = match rest[last_slash..].rfind(':') {
            Some(i) => (
                &rest[..last_slash + i],
                Some(rest[last_slash + i + 1..].to_owned()),
            ),
            None => (rest, None),
        };
        Self {
            repository: repository.to_owned(),
            tag,
            digest,
        }
    }

    /// Name under which the image a service ran before an update is kept:
    /// `lar-rollback/<app>-<service>:prev`, lowercase and registry-safe.
    pub fn rollback(app: &super::AppId, service: &str) -> Self {
        let service: String = service
            .chars()
            .map(|c| {
                if c.is_ascii_alphanumeric() {
                    c.to_ascii_lowercase()
                } else {
                    '-'
                }
            })
            .collect();
        Self {
            repository: format!("lar-rollback/{app}-{}", service.trim_matches('-')),
            tag: Some("prev".into()),
            digest: None,
        }
    }

    /// The tag Docker assumes when none is written.
    pub fn tag_or_latest(&self) -> &str {
        self.tag.as_deref().unwrap_or("latest")
    }

    /// Whether the same reference can point to a newer image tomorrow.
    ///
    /// A tag without a single digit names a channel (`latest`, `stable`,
    /// `nightly`, `alpine`...), not a release, so its image moves; a tag with a
    /// number (`1.27`, `v2-alpine`) is taken as fixed. A digest never moves.
    pub fn is_moving(&self) -> bool {
        self.digest.is_none() && !self.tag_or_latest().bytes().any(|b| b.is_ascii_digit())
    }
}

impl fmt::Display for ImageRef {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.repository)?;
        if let Some(tag) = &self.tag {
            write!(f, ":{tag}")?;
        }
        if let Some(digest) = &self.digest {
            write!(f, "@{digest}")?;
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn splits_references() {
        let r = ImageRef::parse("localhost:5000/a/b:1.2@sha256:ff");
        assert_eq!(r.repository, "localhost:5000/a/b");
        assert_eq!(r.tag.as_deref(), Some("1.2"));
        assert_eq!(r.digest.as_deref(), Some("sha256:ff"));
        assert_eq!(r.to_string(), "localhost:5000/a/b:1.2@sha256:ff");

        let r = ImageRef::parse("localhost:5000/nginx");
        assert_eq!(
            (r.repository.as_str(), r.tag.as_deref()),
            ("localhost:5000/nginx", None)
        );
        assert_eq!(r.tag_or_latest(), "latest");
    }

    #[test]
    fn rollback_names_are_registry_safe() {
        let id = super::super::AppId::parse("immich").unwrap();
        assert_eq!(
            ImageRef::rollback(&id, "Machine_Learning").to_string(),
            "lar-rollback/immich-machine-learning:prev"
        );
    }

    #[test]
    fn knows_moving_tags() {
        assert!(ImageRef::parse("nginx").is_moving());
        assert!(ImageRef::parse("nginx:stable").is_moving());
        assert!(!ImageRef::parse("nginx:1.27").is_moving());
        assert!(!ImageRef::parse("nginx:latest@sha256:aa").is_moving());
        for tag in [
            "latest", "stable", "main", "master", "nightly", "edge", "beta", "dev", "alpine",
        ] {
            assert!(
                ImageRef::parse(&format!("ghcr.io/a/b:{tag}")).is_moving(),
                "{tag}"
            );
        }
        for tag in ["1", "v2.3.4", "1.27-alpine", "2024.10.1", "beta-1.2", "develop-1"] {
            assert!(!ImageRef::parse(&format!("a/b:{tag}")).is_moving(), "{tag}");
        }
    }

    #[test]
    fn shortens_digests() {
        assert_eq!(short_digest("sha256:0123456789abcdef"), "sha256:01234567");
        assert_eq!(short_digest("sha256:ab"), "sha256:ab");
    }
}
