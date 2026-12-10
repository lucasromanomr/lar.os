//! The pretend machine's other ports: settings, networks, GPU and custom sources.

use async_trait::async_trait;
use lar_domain::DomainError;
use lar_domain::apps::{AppId, AppNetworks, AppSettings, AppSettingsRepository, GpuDevices, GpuProbe};

use super::app_jobs_world::{STORE_COMPOSE, World};

#[async_trait]
impl AppSettingsRepository for World {
    async fn get(&self, _: &AppId) -> Result<AppSettings, DomainError> {
        Ok(self.settings.lock().unwrap().clone())
    }
    async fn save(&self, _: &AppId, settings: &AppSettings) -> Result<(), DomainError> {
        *self.settings.lock().unwrap() = settings.clone();
        Ok(())
    }
    async fn delete(&self, _: &AppId) -> Result<(), DomainError> {
        Ok(())
    }
}

/// A Raspberry Pi: a render node and the codec nodes, owned by groups 44 and 993.
#[async_trait]
impl GpuProbe for World {
    async fn detect(&self) -> Result<GpuDevices, DomainError> {
        Ok(GpuDevices {
            render_nodes: vec!["/dev/dri/renderD128".into()],
            video_devices: vec!["/dev/video10".into(), "/dev/media0".into()],
            groups: vec![44, 993],
            nvidia: false,
        })
    }
}

#[async_trait]
impl AppNetworks for World {
    async fn ensure_network(&self, _: &str) -> Result<(), DomainError> {
        Ok(())
    }
}

/// Custom sources answered from fixed text: the routes' mapping is what is tested.
#[async_trait]
impl lar_domain::apps::ComposeSources for World {
    async fn fetch(&self, url: &lar_domain::apps::ComposeUrl) -> Result<String, DomainError> {
        match url.as_str() {
            "https://example.com/app.yml" => Ok(STORE_COMPOSE.into()),
            _ => Err(DomainError::Unavailable("the file could not be downloaded")),
        }
    }

    fn convert_docker_run(&self, command: &str) -> Result<lar_domain::apps::ConvertedCompose, DomainError> {
        if command.contains("--bogus") {
            return Err(
                DomainError::invalid("custom_flags_unsupported", "unsupported options: --bogus")
                    .with("flags", "--bogus"),
            );
        }
        Ok(lar_domain::apps::ConvertedCompose {
            compose: "services:\n  demo:\n    image: busybox\n    privileged: true\n    ports: ['9000:80']\n"
                .into(),
            name: Some("demo".into()),
            warnings: vec!["--rm is ignored".into()],
        })
    }

    fn convert_form(
        &self,
        form: &lar_domain::apps::AppForm,
    ) -> Result<lar_domain::apps::ConvertedCompose, DomainError> {
        Ok(lar_domain::apps::ConvertedCompose {
            compose: format!("services:\n  {}:\n    image: {}\n", form.name, form.image),
            name: None,
            warnings: vec![],
        })
    }
}
