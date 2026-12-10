//! Adapter: custom app sources, through `lar-compose` for the conversions and
//! a guarded `https` download for links.

use std::time::Duration;

use async_trait::async_trait;
use lar_compose::Conversion;
use lar_domain::DomainError;
use lar_domain::apps::{AppForm, ComposeSources, ComposeUrl, ConvertedCompose};

use super::convert_error::convert_error;
use super::public_https::{Limits, fetch_text};

/// Converts `docker run` commands and forms, and downloads Compose files from
/// public `https` links (1 MiB, 15 seconds and 3 redirects at most).
#[derive(Debug, Clone, Copy, Default)]
pub struct LarComposeSources;

impl LarComposeSources {
    const LIMITS: Limits = Limits {
        max_bytes: 1024 * 1024,
        timeout: Duration::from_secs(15),
        max_redirects: 3,
    };
}

#[async_trait]
impl ComposeSources for LarComposeSources {
    async fn fetch(&self, url: &ComposeUrl) -> Result<String, DomainError> {
        fetch_text(url.as_str(), Self::LIMITS).await
    }

    fn convert_docker_run(&self, command: &str) -> Result<ConvertedCompose, DomainError> {
        lar_compose::from_docker_run(command)
            .map(converted)
            .map_err(convert_error)
    }

    fn convert_form(&self, form: &AppForm) -> Result<ConvertedCompose, DomainError> {
        let form = lar_compose::Form {
            name: form.name.clone(),
            image: form.image.clone(),
            ports: form
                .ports
                .iter()
                .map(|p| lar_compose::FormPort {
                    host: p.host,
                    container: p.container,
                    udp: p.udp,
                })
                .collect(),
            volumes: form
                .volumes
                .iter()
                .map(|v| lar_compose::FormVolume {
                    host: v.host.clone(),
                    container: v.container.clone(),
                    read_only: v.read_only,
                })
                .collect(),
            env: form.env.clone(),
            restart: form.restart.clone(),
            memory_mib: form.memory_mib,
        };
        lar_compose::from_form(&form)
            .map(converted)
            .map_err(convert_error)
    }
}

fn converted(c: Conversion) -> ConvertedCompose {
    ConvertedCompose {
        compose: c.yaml,
        name: c.name,
        warnings: c.warnings,
    }
}

#[cfg(test)]
mod tests {
    use lar_domain::apps::FormPort;

    use super::*;

    #[test]
    fn maps_conversions_and_errors() {
        let s = LarComposeSources;
        let c = s
            .convert_docker_run("docker run -p 80:80 --name web nginx")
            .unwrap();
        assert_eq!(c.name.as_deref(), Some("web"));
        assert!(c.compose.contains("80:80"));
        let err = s.convert_docker_run("docker run --bogus nginx").unwrap_err();
        assert_eq!(err.code(), Some("custom_flags_unsupported"));
        assert_eq!(err.to_string(), "unsupported options: --bogus");
        let form = AppForm {
            image: "nginx".into(),
            ports: vec![FormPort {
                host: 8080,
                container: 80,
                udp: true,
            }],
            ..AppForm::default()
        };
        assert!(s.convert_form(&form).unwrap().compose.contains("8080:80/udp"));
    }
}
