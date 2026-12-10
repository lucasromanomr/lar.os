//! Adapter: shared Docker networks through the Engine API.

use async_trait::async_trait;
use bollard::errors::Error as DockerError;
use bollard::models::NetworkCreateRequest;
use lar_domain::DomainError;
use lar_domain::apps::AppNetworks;

use super::BollardEngine;
use super::docker_convert::map_err;

#[async_trait]
impl AppNetworks for BollardEngine {
    async fn ensure_network(&self, name: &str) -> Result<(), DomainError> {
        let docker = self.docker()?;
        match docker.inspect_network(name, None).await {
            Ok(_) => return Ok(()),
            Err(DockerError::DockerResponseServerError { status_code: 404, .. }) => {}
            Err(e) => return Err(map_err(e)),
        }
        let request = NetworkCreateRequest {
            name: name.to_owned(),
            driver: Some("bridge".into()),
            labels: Some([("io.lar.managed".to_owned(), "true".to_owned())].into()),
            ..NetworkCreateRequest::default()
        };
        match docker.create_network(request).await {
            Ok(_) => Ok(()),
            // Created meanwhile by another job.
            Err(DockerError::DockerResponseServerError { status_code: 409, .. }) => Ok(()),
            Err(e) => Err(map_err(e)),
        }
    }
}
