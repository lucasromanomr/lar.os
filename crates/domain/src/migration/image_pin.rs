//! Pins an app taken over from another system to the exact images its old
//! containers run. The old compose file names tags; a tag may have moved to a
//! newer build since the containers were created, and starting that build on
//! the old volumes could upgrade the app's data with no way back.

use crate::apps::{ComposeFile, ImageRef};

/// The image one of the old project's containers runs, as Docker reports it.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct RunningImage {
    /// The Compose service the container belongs to.
    pub service: String,
    /// The image name the container was created from (`nginx:1.27`); Docker
    /// shows the image id instead when that name now points elsewhere.
    pub image: String,
    /// Registry digests of the exact image it runs (`nginx@sha256:…`); empty
    /// for an image built or loaded on this machine.
    pub repo_digests: Vec<String>,
}

/// Points every service of `file` at `repository:tag@sha256:…`, the registry
/// build its old container runs. Returns `service (image)` for each service
/// left on its tag: no container for it, or an image with no registry digest
/// (built here). Those keep their tag, so the preview warns about them.
pub fn pin_running_images(file: &mut ComposeFile, running: &[RunningImage]) -> Vec<String> {
    let mut unpinned = Vec::new();
    for (service, image) in file.images() {
        if image.digest.is_some() {
            continue;
        }
        let pin = running
            .iter()
            .find(|r| r.service == service)
            .and_then(|r| pinned(&image, r));
        match pin {
            Some(pin) => {
                file.set_image(&service, &pin);
            }
            None => unpinned.push(format!("{service} ({image})")),
        }
    }
    unpinned
}

/// The pinned reference for a service whose file names `image`: the name its
/// container was created from (unless Docker only shows an id) plus that
/// repository's registry digest.
fn pinned(image: &ImageRef, running: &RunningImage) -> Option<ImageRef> {
    let created = ImageRef::parse(&running.image);
    let base = if running.image.starts_with("sha256:") || running.image.is_empty() {
        image.clone()
    } else {
        created
    };
    let digest = running.repo_digests.iter().find_map(|d| {
        let (repo, digest) = d.split_once('@')?;
        (same_repository(repo, &base.repository) && digest.starts_with("sha256:")).then_some(digest)
    })?;
    Some(ImageRef {
        digest: Some(digest.to_owned()),
        ..base
    })
}

/// Whether two repository names are the same image, ignoring Docker Hub's
/// implicit `docker.io/` and `library/` prefixes.
fn same_repository(a: &str, b: &str) -> bool {
    let short = |r: &'_ str| -> String {
        let r = r.strip_prefix("docker.io/").unwrap_or(r);
        r.strip_prefix("library/").unwrap_or(r).to_owned()
    };
    short(a) == short(b)
}

#[cfg(test)]
mod tests {
    use super::*;

    const FILE: &str = "services:
  web:
    image: nginx:1.27
  db:
    image: docker.io/library/postgres:16
  tool:
    image: acme/tool:dev
  pinned:
    image: redis:7@sha256:aaa
  lonely:
    image: busybox
";

    fn running(service: &str, image: &str, digests: &[&str]) -> RunningImage {
        RunningImage {
            service: service.into(),
            image: image.into(),
            repo_digests: digests.iter().map(|d| (*d).to_owned()).collect(),
        }
    }

    #[test]
    fn pins_registry_builds_and_lists_the_rest() {
        let mut f = ComposeFile::parse(FILE).unwrap();
        let unpinned = pin_running_images(
            &mut f,
            &[
                running(
                    "web",
                    "nginx:1.27",
                    &["other/nginx@sha256:no", "nginx@sha256:web"],
                ),
                running("db", "postgres:16", &["postgres@sha256:db"]),
                running("tool", "acme/tool:dev", &[]),
                running("pinned", "redis:7", &["redis@sha256:new"]),
            ],
        );
        let images: Vec<String> = f.images().iter().map(|(s, i)| format!("{s}={i}")).collect();
        assert_eq!(
            images,
            [
                "web=nginx:1.27@sha256:web",
                "db=postgres:16@sha256:db",
                "tool=acme/tool:dev",
                "pinned=redis:7@sha256:aaa",
                "lonely=busybox"
            ]
        );
        assert_eq!(unpinned, ["tool (acme/tool:dev)", "lonely (busybox)"]);
    }

    #[test]
    fn a_moved_tag_keeps_the_name_the_container_ran() {
        let mut f = ComposeFile::parse("services:\n  web:\n    image: nginx:1.28\n").unwrap();
        let unpinned = pin_running_images(&mut f, &[running("web", "nginx:1.27", &["nginx@sha256:old"])]);
        assert!(unpinned.is_empty());
        assert_eq!(f.images()[0].1.to_string(), "nginx:1.27@sha256:old");
        let mut g = ComposeFile::parse("services:\n  web:\n    image: nginx:1.28\n").unwrap();
        pin_running_images(&mut g, &[running("web", "sha256:abc", &["nginx@sha256:old"])]);
        assert_eq!(g.images()[0].1.to_string(), "nginx:1.28@sha256:old");
    }
}
