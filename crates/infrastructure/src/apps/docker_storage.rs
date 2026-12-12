//! Independent deadlines for storage and registry metadata keep offline plans usable.

use std::collections::BTreeSet;
use std::path::Path;
use std::sync::LazyLock;
use std::time::Duration;

use bollard::query_parameters::ListImagesOptionsBuilder;
use lar_domain::apps::{ImageRef, ImageStorage, ImageStore};
use lar_domain::volumes::SpaceProbe;
use tokio::time::timeout;

use super::BollardEngine;
use crate::volumes::StatvfsSpaceProbe;

const LIMIT: Duration = Duration::from_secs(2);
static SPACE: LazyLock<StatvfsSpaceProbe> = LazyLock::new(StatvfsSpaceProbe::default);

/// A remote daemon's data directory would refer to a different filesystem.
pub(super) fn local_daemon() -> bool {
    match std::env::var("DOCKER_HOST") {
        Ok(host) => host.starts_with("unix://"),
        Err(std::env::VarError::NotPresent) => true,
        Err(std::env::VarError::NotUnicode(_)) => false,
    }
}

async fn free_bytes(engine: &BollardEngine) -> Option<u64> {
    if !local_daemon() {
        return None;
    }
    let root = engine.docker().ok()?.info().await.ok()?.docker_root_dir?;
    let path = Path::new(&root);
    if !path.is_absolute() {
        return None;
    }
    let usage = SPACE.usage(path).await.ok()??;
    Some(usage.total_bytes.saturating_sub(usage.used_bytes))
}

async fn configs(engine: &BollardEngine, image: Option<&ImageRef>) -> Option<BTreeSet<String>> {
    image?;
    let options = ListImagesOptionsBuilder::new().all(true).build();
    let images = engine.docker().ok()?.list_images(Some(options)).await.ok()?;
    Some(images.into_iter().map(|image| image.id).collect())
}

async fn digest(engine: &BollardEngine, image: Option<&ImageRef>) -> Option<String> {
    let image = image?;
    if let Some(tag) = &image.digest {
        return Some(tag.clone());
    }
    engine.remote_digest(image).await.ok()
}

pub(super) async fn inspect(engine: &BollardEngine, image: Option<&ImageRef>) -> ImageStorage {
    let (space, local, remote) = tokio::join!(
        timeout(LIMIT, free_bytes(engine)),
        timeout(LIMIT, configs(engine, image)),
        timeout(LIMIT, digest(engine, image)),
    );
    ImageStorage {
        free_bytes: space.ok().flatten(),
        local_configs: local.ok().flatten(),
        registry_digest: remote.ok().flatten(),
    }
}
