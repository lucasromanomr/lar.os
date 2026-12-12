//! Adapter: container images through the Docker API (pull, tag, inspect, registry digests).

use std::time::Duration;

use async_trait::async_trait;
use bollard::errors::Error as DockerError;
use bollard::models::ImageInspect;
use bollard::query_parameters::{CreateImageOptionsBuilder, TagImageOptionsBuilder};
use futures_util::StreamExt;
use lar_domain::DomainError;
use lar_domain::apps::{ImageRef, ImageStore, LocalImage, PullProgress, VERSION_LABEL};
use time::OffsetDateTime;
use time::format_description::well_known::Rfc3339;

use super::BollardEngine;
use super::docker_convert::map_err;
use super::docker_pull::LayerProgress;

/// `404` means the image is not here; everything else maps as usual.
fn image_err(image: &ImageRef, e: DockerError) -> DomainError {
    match e {
        DockerError::DockerResponseServerError { status_code: 404, .. } => {
            DomainError::NotFound(format!("image {image}"))
        }
        other => map_err(other),
    }
}

/// The parts of `docker image inspect` the version display and the data
/// folder owners need.
fn local_image(found: ImageInspect) -> LocalImage {
    let (labels, user) = found.config.map(|c| (c.labels, c.user)).unwrap_or_default();
    LocalImage {
        repo_digests: found.repo_digests.unwrap_or_default(),
        version: labels.and_then(|mut labels| labels.remove(VERSION_LABEL)),
        user: user.filter(|u| !u.trim().is_empty()),
        platform: platform_name(found.os.as_deref(), found.architecture.as_deref()),
        created: found
            .created
            .and_then(|c| OffsetDateTime::parse(&c, &Rfc3339).ok()),
    }
}

fn platform_name(os: Option<&str>, arch: Option<&str>) -> Option<String> {
    let (os, arch) = (os?, arch?);
    // Attestations can appear in an image index with platform unknown/unknown.
    (!matches!(os, "" | "unknown") && !matches!(arch, "" | "unknown")).then(|| format!("{os}/{arch}"))
}

#[async_trait]
impl ImageStore for BollardEngine {
    async fn container_digest(
        &self,
        container: &str,
        repository: &str,
    ) -> Result<Option<String>, DomainError> {
        let docker = self.docker()?;
        let Some(image) = docker
            .inspect_container(container, None)
            .await
            .map_err(map_err)?
            .image
        else {
            return Ok(None);
        };
        let found = docker
            .inspect_image(&image, None::<bollard::query_parameters::InspectImageOptions>)
            .await
            .map_err(map_err)?;
        Ok(local_image(found).digest(repository))
    }

    async fn storage(&self, reviewed: Option<&ImageRef>) -> lar_domain::apps::ImageStorage {
        super::docker_storage::inspect(self, reviewed).await
    }

    async fn pull(
        &self,
        image: &ImageRef,
        progress: &(dyn Fn(PullProgress) + Send + Sync),
    ) -> Result<(), DomainError> {
        let docker = self.docker()?;
        // Closed only if the engine is dropped, which ends every pull anyway.
        let _permit = self
            .pulls
            .acquire()
            .await
            .map_err(|e| DomainError::external("docker", e))?;
        let options = match &image.digest {
            Some(digest) => {
                CreateImageOptionsBuilder::new().from_image(&format!("{}@{digest}", image.repository))
            }
            None => CreateImageOptionsBuilder::new()
                .from_image(&image.repository)
                .tag(image.tag_or_latest()),
        }
        .build();
        let mut stream = docker.create_image(Some(options), None, None);
        let mut layers = LayerProgress::default();
        while let Some(message) = stream.next().await {
            let info = message.map_err(|e| image_err(image, e))?;
            if let Some(totals) = layers.update(&info) {
                progress(totals);
            }
        }
        Ok(())
    }

    async fn tag(&self, source: &ImageRef, target: &ImageRef) -> Result<(), DomainError> {
        let options = TagImageOptionsBuilder::new()
            .repo(&target.repository)
            .tag(target.tag_or_latest())
            .build();
        self.docker()?
            .tag_image(&source.to_string(), Some(options))
            .await
            .map_err(|e| image_err(source, e))
    }

    async fn exists(&self, image: &ImageRef) -> Result<bool, DomainError> {
        match self
            .docker()?
            .inspect_image(
                &image.to_string(),
                None::<bollard::query_parameters::InspectImageOptions>,
            )
            .await
        {
            Ok(_) => Ok(true),
            Err(e) => match image_err(image, e) {
                DomainError::NotFound(_) => Ok(false),
                other => Err(other),
            },
        }
    }

    async fn local_image(&self, image: &ImageRef) -> Result<Option<LocalImage>, DomainError> {
        match self
            .docker()?
            .inspect_image(
                &image.to_string(),
                None::<bollard::query_parameters::InspectImageOptions>,
            )
            .await
        {
            Ok(found) => Ok(Some(local_image(found))),
            Err(e) => match image_err(image, e) {
                DomainError::NotFound(_) => Ok(None),
                other => Err(other),
            },
        }
    }

    async fn remote_digest(&self, image: &ImageRef) -> Result<String, DomainError> {
        let found = self
            .docker()?
            .inspect_registry_image(&image.to_string(), None)
            .await
            .map_err(|e| image_err(image, e))?;
        found
            .descriptor
            .digest
            .ok_or_else(|| DomainError::external("registry", "no digest in the answer"))
    }

    async fn remote_platforms(&self, image: &ImageRef) -> Result<Vec<String>, DomainError> {
        let name = image.to_string();
        let found = tokio::time::timeout(
            Duration::from_secs(5),
            self.docker()?.inspect_registry_image(&name, None),
        )
        .await
        .map_err(|e| DomainError::external("image platform lookup", e))?
        .map_err(|e| image_err(image, e))?;
        Ok(found
            .platforms
            .iter()
            .filter_map(|p| platform_name(p.os.as_deref(), p.architecture.as_deref()))
            .collect())
    }
}

#[cfg(test)]
mod tests {
    use std::collections::HashMap;

    use bollard::models::ImageConfig;

    use super::*;

    #[test]
    fn reads_digests_version_label_and_build_date() {
        let found = ImageInspect {
            repo_digests: Some(vec!["nginx@sha256:aa".into()]),
            os: Some("linux".into()),
            architecture: Some("arm64".into()),
            created: Some("2026-11-28T10:20:30.123456789Z".into()),
            config: Some(ImageConfig {
                labels: Some(HashMap::from([(VERSION_LABEL.to_owned(), "1.27.3".to_owned())])),
                ..ImageConfig::default()
            }),
            ..ImageInspect::default()
        };
        let image = local_image(found);
        assert_eq!(image.repo_digests, ["nginx@sha256:aa"]);
        assert_eq!(image.version.as_deref(), Some("1.27.3"));
        assert_eq!(image.platform.as_deref(), Some("linux/arm64"));
        assert_eq!(image.created.map(|c| c.unix_timestamp()), Some(1_795_861_230));
        assert_eq!(local_image(ImageInspect::default()), LocalImage::default());
    }

    #[test]
    fn ignores_incomplete_or_attestation_platforms() {
        assert_eq!(platform_name(None, Some("amd64")), None);
        assert_eq!(platform_name(Some("unknown"), Some("unknown")), None);
        assert_eq!(
            platform_name(Some("windows"), Some("amd64")).as_deref(),
            Some("windows/amd64")
        );
    }
}
