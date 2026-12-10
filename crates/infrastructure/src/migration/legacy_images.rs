//! Reads which image each container of an old Compose project runs, by image
//! id, so a migration can pin the exact build instead of trusting the tag.

use bollard::Docker;
use bollard::models::{ContainerSummary, ImageInspect};
use bollard::query_parameters::InspectImageOptions;
use lar_domain::DomainError;
use lar_domain::migration::RunningImage;

use crate::apps::{SERVICE_LABEL, map_err};

/// One entry per container that names its Compose service. The registry
/// digests come from the image the container runs (its id), not from the tag.
pub(super) async fn running_images(
    docker: &Docker,
    containers: &[ContainerSummary],
) -> Result<Vec<RunningImage>, DomainError> {
    let mut images = Vec::new();
    for c in containers {
        let Some(service) = c.labels.as_ref().and_then(|l| l.get(SERVICE_LABEL)) else {
            continue;
        };
        let Some(id) = c.image_id.as_deref().filter(|id| !id.is_empty()) else {
            continue;
        };
        let inspect = docker
            .inspect_image(id, None::<InspectImageOptions>)
            .await
            .map_err(map_err)?;
        images.push(running(service, c.image.as_deref(), inspect));
    }
    Ok(images)
}

fn running(service: &str, image: Option<&str>, inspect: ImageInspect) -> RunningImage {
    RunningImage {
        service: service.to_owned(),
        image: image.unwrap_or_default().to_owned(),
        repo_digests: inspect.repo_digests.unwrap_or_default(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keeps_the_service_name_and_digests() {
        let inspect = ImageInspect {
            repo_digests: Some(vec!["nginx@sha256:abc".into()]),
            ..ImageInspect::default()
        };
        let r = running("web", Some("nginx:1.27"), inspect);
        assert_eq!(
            r,
            RunningImage {
                service: "web".into(),
                image: "nginx:1.27".into(),
                repo_digests: vec!["nginx@sha256:abc".into()],
            }
        );
        assert!(
            running("db", None, ImageInspect::default())
                .repo_digests
                .is_empty()
        );
    }
}
