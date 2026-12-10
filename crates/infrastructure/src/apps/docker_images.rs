use async_trait::async_trait;
use bollard::errors::Error as DockerError;
use bollard::query_parameters::{CreateImageOptionsBuilder, TagImageOptionsBuilder};
use futures_util::StreamExt;
use lar_domain::DomainError;
use lar_domain::apps::{ImageRef, ImageStore, PullProgress};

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

#[async_trait]
impl ImageStore for BollardEngine {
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

    async fn local_digests(&self, image: &ImageRef) -> Result<Vec<String>, DomainError> {
        let found = self
            .docker()?
            .inspect_image(
                &image.to_string(),
                None::<bollard::query_parameters::InspectImageOptions>,
            )
            .await
            .map_err(|e| image_err(image, e))?;
        Ok(found.repo_digests.unwrap_or_default())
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
}
