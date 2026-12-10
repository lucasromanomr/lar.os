//! Images named by installed LarOS apps, compared the way Docker resolves names.

use std::collections::BTreeSet;

use super::DockerImage;
use crate::apps::ImageRef;

/// What installed apps need kept: the images their Compose files and pins
/// name, and their Compose projects (`lar-<id>`).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct InstalledImages {
    pub images: Vec<ImageRef>,
    pub projects: BTreeSet<String>,
}

impl InstalledImages {
    /// Whether an app names `image`, by tag or by digest.
    pub fn names(&self, image: &DockerImage) -> bool {
        self.images.iter().any(|wanted| matches(wanted, image))
    }

    /// Whether `project` is an installed app's.
    pub fn owns_project(&self, project: &str) -> bool {
        self.projects.contains(project)
    }
}

/// Same digest (whatever the name), or same repository and tag after Docker
/// Hub normalisation.
fn matches(wanted: &ImageRef, image: &DockerImage) -> bool {
    if let Some(digest) = &wanted.digest
        && image
            .digests
            .iter()
            .any(|d| d.rsplit_once('@').is_some_and(|(_, have)| have == digest))
    {
        return true;
    }
    let repository = canonical(&wanted.repository);
    image.tags.iter().any(|tag| {
        let have = ImageRef::parse(tag);
        canonical(&have.repository) == repository && have.tag_or_latest() == wanted.tag_or_latest()
    })
}

/// `nginx` and `docker.io/library/nginx` are one repository, and so are
/// `user/app` and `index.docker.io/user/app`.
fn canonical(repository: &str) -> String {
    let lower = repository.to_ascii_lowercase();
    let hub_path = ["docker.io/", "index.docker.io/", "registry-1.docker.io/"]
        .iter()
        .find_map(|host| lower.strip_prefix(host));
    if let Some(path) = hub_path {
        return on_hub(path);
    }
    let first = lower.split('/').next().unwrap_or_default();
    if lower.contains('/') && (first.contains('.') || first.contains(':') || first == "localhost") {
        return lower;
    }
    on_hub(&lower)
}

/// A Docker Hub path in full: official images live under `library/`.
fn on_hub(path: &str) -> String {
    if path.contains('/') {
        format!("docker.io/{path}")
    } else {
        format!("docker.io/library/{path}")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn image(tags: &[&str], digests: &[&str]) -> DockerImage {
        DockerImage {
            id: "sha256:aa".into(),
            tags: tags.iter().map(|t| (*t).to_owned()).collect(),
            digests: digests.iter().map(|d| (*d).to_owned()).collect(),
            ..DockerImage::default()
        }
    }

    fn named(refs: &[&str]) -> InstalledImages {
        InstalledImages {
            images: refs.iter().map(|r| ImageRef::parse(r)).collect(),
            projects: BTreeSet::new(),
        }
    }

    #[test]
    fn docker_hub_names_match_in_every_spelling() {
        let nginx = image(&["nginx:latest"], &[]);
        for r in [
            "nginx",
            "nginx:latest",
            "docker.io/library/nginx",
            "index.docker.io/library/nginx:latest",
        ] {
            assert!(named(&[r]).names(&nginx), "{r}");
        }
        assert!(!named(&["nginx:1.27"]).names(&nginx));
        assert!(
            named(&["docker.io/linuxserver/jellyfin:10"]).names(&image(&["linuxserver/jellyfin:10"], &[]))
        );
    }

    #[test]
    fn other_registries_keep_their_host() {
        let ghcr = image(&["ghcr.io/immich-app/server:v1"], &[]);
        assert!(named(&["ghcr.io/immich-app/server:v1"]).names(&ghcr));
        assert!(!named(&["immich-app/server:v1"]).names(&ghcr));
        assert!(named(&["localhost:5000/app"]).names(&image(&["localhost:5000/app:latest"], &[])));
    }

    #[test]
    fn a_pinned_digest_matches_without_the_tag() {
        let pinned = image(&[], &["ghcr.io/a/b@sha256:ff"]);
        assert!(named(&["ghcr.io/a/b:1@sha256:ff"]).names(&pinned));
        assert!(!named(&["ghcr.io/a/b@sha256:ee"]).names(&pinned));
    }
}
