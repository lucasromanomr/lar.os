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

/// Tags whose image changes without the tag changing. Their updates are found
/// by comparing digests with the registry instead of comparing versions.
const MOVING_TAGS: [&str; 8] = [
    "latest", "stable", "main", "master", "nightly", "edge", "release", "lts",
];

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
    pub fn is_moving(&self) -> bool {
        self.digest.is_none() && MOVING_TAGS.contains(&self.tag_or_latest())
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
    }
}
