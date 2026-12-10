use lar_domain::store::{Category, ServicePort, StoreApp};
use serde::Serialize;
use ts_rs::TS;

/// An app of the store as the listing shows it.
#[derive(Debug, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct StoreAppDto {
    pub id: String,
    pub name: String,
    pub tagline: String,
    pub category: String,
    pub developer: String,
    pub icon: String,
    pub architectures: Vec<String>,
    /// Whether the app runs on this server's processor.
    pub supported: bool,
    pub version: String,
}

/// Everything about one store app: `GET /api/v1/store/apps/{id}`.
#[derive(Debug, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct StoreAppDetailDto {
    #[serde(flatten)]
    #[ts(flatten)]
    pub summary: StoreAppDto,
    pub description: String,
    pub screenshots: Vec<String>,
    pub main_service: String,
    pub web_port: Option<u16>,
    pub web_path: String,
    pub ports: Vec<StorePortDto>,
    /// The compose file as the store wrote it.
    pub compose: String,
}

/// A host port the app publishes.
#[derive(Debug, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct StorePortDto {
    pub service: String,
    pub published: u16,
    pub target: u16,
    /// `tcp` or `udp`.
    pub protocol: String,
}

#[derive(Debug, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct CategoryDto {
    pub name: String,
    /// Icon name from the store's icon font (Material Design Icons names).
    pub icon: String,
    pub description: String,
}

impl StoreAppDto {
    pub fn new(a: &StoreApp, arch: &str) -> Self {
        Self {
            id: a.id.as_str().to_owned(),
            name: a.name.clone(),
            tagline: a.tagline.clone(),
            category: a.category.clone(),
            developer: a.developer.clone(),
            icon: a.icon.clone(),
            architectures: a.architectures.clone(),
            supported: a.supports(arch),
            version: a.version.clone(),
        }
    }
}

impl StoreAppDetailDto {
    pub fn new(a: StoreApp, arch: &str) -> Self {
        Self {
            summary: StoreAppDto::new(&a, arch),
            compose: a.compose.to_string(),
            description: a.description,
            screenshots: a.screenshots,
            main_service: a.main_service,
            web_port: a.web_port,
            web_path: a.web_path,
            ports: a.ports.into_iter().map(Into::into).collect(),
        }
    }
}

impl From<ServicePort> for StorePortDto {
    fn from(p: ServicePort) -> Self {
        Self {
            service: p.service,
            published: p.published,
            target: p.target,
            protocol: p.protocol.as_str().to_owned(),
        }
    }
}

impl From<Category> for CategoryDto {
    fn from(c: Category) -> Self {
        Self {
            name: c.name,
            icon: c.icon,
            description: c.description,
        }
    }
}
