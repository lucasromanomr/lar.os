//! HTTP handling and pagination shared by the tunnel administration calls.

use std::time::Duration;

use lar_domain::DomainError;
use lar_domain::certificates::ApiToken;
use reqwest::{RequestBuilder, StatusCode};
use serde::Deserialize;
use serde::de::DeserializeOwned;

const API: &str = "https://api.cloudflare.com/client/v4";
const PAGE_SIZE: usize = 50;
const MAX_PAGES: usize = 100;

/// Cloudflare adapter for tunnel discovery and lifecycle operations.
#[derive(Debug)]
pub struct CloudflareTunnelAdmin {
    pub(super) http: reqwest::Client,
    pub(super) endpoint: String,
}

impl CloudflareTunnelAdmin {
    /// Builds the Cloudflare client with bounded requests and no redirects.
    pub fn new() -> Result<Self, DomainError> {
        Self::with_endpoint(API)
    }

    pub(super) fn with_endpoint(endpoint: &str) -> Result<Self, DomainError> {
        crate::certificates::install_crypto_provider();
        let http = reqwest::Client::builder()
            .timeout(Duration::from_secs(30))
            .redirect(reqwest::redirect::Policy::none())
            .user_agent("lar")
            .build()
            .map_err(|_| DomainError::external("cloudflare", "HTTP client setup failed"))?;
        Ok(Self {
            http,
            endpoint: endpoint.trim_end_matches('/').to_owned(),
        })
    }

    pub(super) async fn pages<T: DeserializeOwned>(
        &self,
        token: &ApiToken,
        request: impl Fn() -> RequestBuilder,
    ) -> Result<Vec<T>, Failure> {
        let mut all = Vec::new();
        for page in 1..=MAX_PAGES {
            let req = request().query(&[("page", page), ("per_page", PAGE_SIZE)]);
            let response: Envelope<Vec<T>> = self.call(token, req).await?;
            let info = response.result_info.unwrap_or_default();
            let items = response.result.ok_or(Failure::InvalidResponse)?;
            let short = items.len() < info.per_page.filter(|size| *size > 0).unwrap_or(PAGE_SIZE);
            let empty = items.is_empty();
            all.extend(items);
            let last = if let Some(pages) = info.total_pages {
                page >= pages
            } else if let Some(count) = info.total_count {
                all.len() >= count
            } else {
                short
            };
            if last {
                return Ok(all);
            }
            if empty {
                return Err(Failure::InvalidResponse);
            }
        }
        Err(Failure::PageLimit)
    }

    pub(super) async fn call<T: DeserializeOwned>(
        &self,
        token: &ApiToken,
        request: RequestBuilder,
    ) -> Result<Envelope<T>, Failure> {
        let response = request
            .bearer_auth(token.expose())
            .send()
            .await
            .map_err(|_| Failure::Transport)?;
        let status = response.status();
        if status == StatusCode::NO_CONTENT {
            return Ok(Envelope {
                success: true,
                result: None,
                result_info: None,
            });
        }
        if !status.is_success() {
            return Err(match status {
                StatusCode::BAD_REQUEST => {
                    // Cloudflare sometimes reports malformed authentication as HTTP 400.
                    // Classify the error without retaining any provider text.
                    match response.json::<ErrorEnvelope>().await {
                        Ok(body) if body.errors.iter().any(ApiMessage::token_refused) => {
                            Failure::TokenRefused
                        }
                        Ok(body) if body.errors.iter().any(ApiMessage::name_taken) => Failure::NameTaken,
                        _ => Failure::Http(status),
                    }
                }
                _ => Failure::Http(status),
            });
        }
        let body = response
            .json::<Envelope<T>>()
            .await
            .map_err(|_| Failure::InvalidResponse)?;
        if body.success {
            Ok(body)
        } else {
            Err(Failure::InvalidResponse)
        }
    }

    pub(super) async fn read<T: DeserializeOwned>(
        &self,
        token: &ApiToken,
        request: RequestBuilder,
    ) -> Result<T, Failure> {
        self.call(token, request)
            .await?
            .result
            .ok_or(Failure::InvalidResponse)
    }
}

#[derive(Deserialize)]
pub(super) struct Envelope<T> {
    success: bool,
    result: Option<T>,
    result_info: Option<PageInfo>,
}

#[derive(Default, Deserialize)]
struct PageInfo {
    per_page: Option<usize>,
    total_pages: Option<usize>,
    total_count: Option<usize>,
}

#[derive(Deserialize)]
struct ErrorEnvelope {
    #[serde(default)]
    errors: Vec<ApiMessage>,
}

#[derive(Deserialize)]
struct ApiMessage {
    #[serde(default)]
    message: String,
    code: Option<u32>,
    #[serde(default)]
    error_chain: Vec<ApiMessage>,
}

impl ApiMessage {
    fn token_refused(&self) -> bool {
        matches!(self.code, Some(6111 | 9109)) || self.error_chain.iter().any(Self::token_refused)
    }

    fn name_taken(&self) -> bool {
        let message = self.message.to_ascii_lowercase();
        message.contains("tunnel with name already exists")
            || message.contains("tunnel with this name already exists")
            || message.contains("tunnel name already exists")
            || message.contains("tunnels_connector_name_taken")
    }
}

pub(super) enum Failure {
    Http(StatusCode),
    NameTaken,
    TokenRefused,
    Transport,
    InvalidResponse,
    PageLimit,
}

impl Failure {
    pub(super) fn mapped(self, forbidden: fn() -> DomainError) -> DomainError {
        match self {
            Self::Http(StatusCode::UNAUTHORIZED) | Self::TokenRefused => token_refused(),
            Self::Http(StatusCode::FORBIDDEN) => forbidden(),
            Self::Http(status) => DomainError::external("cloudflare", format!("HTTP {}", status.as_u16())),
            Self::NameTaken => DomainError::external("cloudflare", "tunnel name is already in use"),
            Self::Transport => DomainError::external("cloudflare", "request failed"),
            Self::InvalidResponse => DomainError::external("cloudflare", "invalid response"),
            Self::PageLimit => DomainError::external("cloudflare", "pagination limit reached"),
        }
    }
}

pub(super) fn token_refused() -> DomainError {
    DomainError::invalid("cloudflare_token_refused", "Cloudflare refused the API token")
}
