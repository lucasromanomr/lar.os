//! Docker's disk usage and the cleanup's removals, through the same lazily
//! connected Engine API client the apps feature uses.
//!
//! Images and containers come from their list endpoints, which every daemon
//! answers the same way; volume and build cache sizes only exist in the
//! disk-usage report (`/system/df`).

use std::collections::HashMap;

use async_trait::async_trait;
use bollard::query_parameters::{
    DataUsageOptions, DataUsageOptionsBuilder, ListContainersOptionsBuilder, ListImagesOptionsBuilder,
    ListVolumesOptions, PruneBuildOptionsBuilder, RemoveContainerOptionsBuilder, RemoveImageOptionsBuilder,
    RemoveVolumeOptionsBuilder,
};
use lar_domain::DomainError;
use lar_domain::docker_space::{DockerImage, DockerInventory, DockerSpace};

use super::docker_space_convert::{build_cache, to_container, to_image, to_volume, volume_sizes};
use crate::apps::{BollardEngine, map_err};

#[async_trait]
impl DockerSpace for BollardEngine {
    async fn inventory(&self) -> Result<DockerInventory, DomainError> {
        let docker = self.docker()?;
        let images = docker
            .list_images(Some(ListImagesOptionsBuilder::new().shared_size(true).build()))
            .await
            .map_err(map_err)?;
        let containers = docker
            .list_containers(Some(
                ListContainersOptionsBuilder::new().all(true).size(true).build(),
            ))
            .await
            .map_err(map_err)?;
        let volumes = docker
            .list_volumes(None::<ListVolumesOptions>)
            .await
            .map_err(map_err)?;
        let df = docker.df(Some(df_options())).await;
        // Sizes are a bonus: the rules judge volumes without them.
        let df = df
            .inspect_err(|e| tracing::warn!(error = %e, "docker disk usage report not read"))
            .unwrap_or_default();
        let sizes: HashMap<String, u64> = volume_sizes(&df);
        Ok(DockerInventory {
            images: images.into_iter().map(to_image).collect(),
            containers: containers.into_iter().filter_map(to_container).collect(),
            volumes: volumes
                .volumes
                .unwrap_or_default()
                .into_iter()
                .map(|v| to_volume(v, &sizes))
                .collect(),
            build_cache: build_cache(&df),
        })
    }

    async fn remove_container(&self, id: &str) -> Result<(), DomainError> {
        // Without `v`: its volumes are the volumes category's to judge.
        let options = RemoveContainerOptionsBuilder::new().v(false).force(false).build();
        self.docker()?
            .remove_container(id, Some(options))
            .await
            .map_err(map_err)
    }

    async fn remove_image(&self, image: &DockerImage) -> Result<(), DomainError> {
        let docker = self.docker()?;
        let options = RemoveImageOptionsBuilder::new()
            .force(false)
            .noprune(false)
            .build();
        // By id, Docker refuses an image with several tags unless forced; tag
        // by tag it removes the image with its last tag.
        let names: Vec<&str> = match image.tags.as_slice() {
            [] | [_] => vec![image.id.as_str()],
            tags => tags.iter().map(String::as_str).collect(),
        };
        for name in names {
            docker
                .remove_image(name, Some(options.clone()), None)
                .await
                .map_err(map_err)?;
        }
        Ok(())
    }

    async fn remove_volume(&self, name: &str) -> Result<(), DomainError> {
        let options = RemoveVolumeOptionsBuilder::new().force(false).build();
        self.docker()?
            .remove_volume(name, Some(options))
            .await
            .map_err(map_err)
    }

    async fn prune_build_cache(&self) -> Result<u64, DomainError> {
        let options = PruneBuildOptionsBuilder::new().all(true).build();
        let pruned = self.docker()?.prune_build(Some(options)).await.map_err(map_err)?;
        Ok(pruned
            .space_reclaimed
            .and_then(|n| u64::try_from(n).ok())
            .unwrap_or(0))
    }
}

/// Options of the disk-usage report. No `type` filter: bollard turns a list
/// into a query string with serde_urlencoded, which cannot encode sequences
/// ("Unable to URLEncode: unsupported value"), so the report asks for every type.
fn df_options() -> DataUsageOptions {
    DataUsageOptionsBuilder::new().verbose(true).build()
}

#[cfg(test)]
mod df_tests {
    #[test]
    fn disk_usage_options_have_no_type_list() {
        let options = super::df_options();
        assert!(options._type.is_none(), "a list can't go in the query string");
        assert!(options.verbose);
    }
}
