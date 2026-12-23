//! `POST /connect`: configure Cloudflare with one API credential.

use axum::Json;
use axum::extract::{State, rejection::JsonRejection};
use lar_application::cloudflare::{ConnectOutcome, ConnectRequest, TunnelCandidate, TunnelChoice};
use lar_domain::DomainError;
use lar_domain::certificates::ApiToken;
use lar_domain::cloudflare::TunnelAccount;
use serde::{Deserialize, Serialize};
use ts_rs::TS;

use super::{CloudflareState, TunnelDto};
use crate::error::ApiError;

/// Dashboard link to create a user token with DNS Edit, Zone Read and Account
/// Settings Read. Add Cloudflare Tunnel: Edit by hand: the dashboard's
/// documented template keys do not include it.
pub const CLOUDFLARE_API_TOKEN_URL: &str = concat!(
    "https://dash.cloudflare.com/profile/api-tokens?permissionGroupKeys=",
    "%5B%7B%22key%22%3A%22dns%22%2C%22type%22%3A%22edit%22%7D%2C",
    "%7B%22key%22%3A%22zone%22%2C%22type%22%3A%22read%22%7D%2C",
    "%7B%22key%22%3A%22account_settings%22%2C%22type%22%3A%22read%22%7D%5D",
    "&accountId=%2A&zoneId=all&name=LarOS",
);

/// Optional credentials and choices for connecting to Cloudflare.
#[derive(Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct ConnectTunnelBody {
    /// API token to validate and save. By default LarOS uses the saved credential.
    #[ts(optional)]
    pub api_token: Option<String>,
    /// Selected account, if LarOS asked for one.
    #[ts(optional)]
    pub account_id: Option<String>,
    /// Selected tunnel or permission to create a new one.
    #[ts(optional)]
    pub choice: Option<TunnelChoiceDto>,
}

impl std::fmt::Debug for ConnectTunnelBody {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("ConnectTunnelBody").finish_non_exhaustive()
    }
}

/// How to proceed after discovery.
#[derive(Debug, Deserialize, TS)]
#[serde(tag = "kind", rename_all = "camelCase")]
#[ts(export)]
pub enum TunnelChoiceDto {
    /// Reuse a matching tunnel.
    Use {
        /// Cloudflare tunnel identifier.
        #[serde(rename = "tunnelId")]
        tunnel_id: String,
    },
    /// Create a new remotely managed tunnel.
    Create,
}

/// Account offered for selection.
#[derive(Debug, Serialize, TS)]
#[ts(export)]
pub struct TunnelAccountDto {
    /// Cloudflare account identifier.
    pub id: String,
    /// Account display name.
    pub name: String,
}

impl From<TunnelAccount> for TunnelAccountDto {
    fn from(account: TunnelAccount) -> Self {
        Self {
            id: account.id,
            name: account.name,
        }
    }
}

/// A tunnel with an ingress rule pointing to this server.
#[derive(Debug, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct TunnelCandidateDto {
    /// Cloudflare tunnel identifier.
    pub id: String,
    /// Tunnel display name.
    pub name: String,
    /// Ingress hostnames that match this LarOS listener.
    pub hostnames: Vec<String>,
    /// Whether Cloudflare reports a live connector.
    pub connector_running: bool,
    /// Whether the connector reads a local configuration file.
    pub managed_locally: bool,
}

impl From<TunnelCandidate> for TunnelCandidateDto {
    fn from(candidate: TunnelCandidate) -> Self {
        Self {
            id: candidate.tunnel.id,
            name: candidate.tunnel.name,
            hostnames: candidate.hostnames,
            connector_running: candidate.tunnel.connector_running,
            managed_locally: candidate.tunnel.managed_locally,
        }
    }
}

/// Result of connecting or discovering which tunnel to use.
#[derive(Debug, Serialize, TS)]
#[serde(tag = "kind", rename_all = "camelCase")]
#[ts(export)]
pub enum ConnectTunnelDto {
    /// The saved tunnel is available.
    Connected {
        /// Current configuration and connector status.
        tunnel: TunnelDto,
    },
    /// Ask the administrator to choose an account.
    ChooseAccount {
        /// Accounts available to this credential.
        accounts: Vec<TunnelAccountDto>,
    },
    /// Ask the administrator to choose a tunnel or create one.
    ChooseTunnel {
        /// Tunnels that already point to this server.
        tunnels: Vec<TunnelCandidateDto>,
    },
}

/// Discover or connect a tunnel using a single Cloudflare API credential.
pub async fn handle(
    State(state): State<CloudflareState>,
    body: Result<Json<ConnectTunnelBody>, JsonRejection>,
) -> Result<Json<ConnectTunnelDto>, ApiError> {
    // A JSON rejection may quote input, which can include a credential.
    let Json(body) = body.map_err(|_| DomainError::Invalid("invalid Cloudflare connect request".into()))?;
    let request = ConnectRequest {
        api_token: body.api_token.as_deref().map(ApiToken::parse).transpose()?,
        account_id: body.account_id,
        choice: body.choice.map(|choice| match choice {
            TunnelChoiceDto::Use { tunnel_id } => TunnelChoice::Use(tunnel_id),
            TunnelChoiceDto::Create => TunnelChoice::Create,
        }),
    };
    // Dropping the HTTP request must not cancel provisioning or its rollback.
    let connect = state.connect_tunnel.clone();
    let outcome = tokio::spawn(async move { connect.execute(request).await })
        .await
        .map_err(|_| DomainError::external("cloudflare connect", "task failed"))??;
    response(&state, outcome).await
}

pub(super) async fn response(
    state: &CloudflareState,
    outcome: ConnectOutcome,
) -> Result<Json<ConnectTunnelDto>, ApiError> {
    let response = match outcome {
        ConnectOutcome::Connected => ConnectTunnelDto::Connected {
            tunnel: super::tunnel::overview(state).await?,
        },
        ConnectOutcome::ChooseAccount(accounts) => ConnectTunnelDto::ChooseAccount {
            accounts: accounts.into_iter().map(Into::into).collect(),
        },
        ConnectOutcome::ChooseTunnel(tunnels) => ConnectTunnelDto::ChooseTunnel {
            tunnels: tunnels.into_iter().map(Into::into).collect(),
        },
    };
    Ok(Json(response))
}

#[cfg(test)]
mod tests {
    use percent_encoding::percent_decode_str;
    use serde_json::{Value, json};

    use super::*;

    #[test]
    fn token_url_prefills_only_documented_permissions() {
        let query = CLOUDFLARE_API_TOKEN_URL.split_once('?').unwrap().1;
        let (permissions, resources) = query.split_once('&').unwrap();
        let permissions = permissions.strip_prefix("permissionGroupKeys=").unwrap();
        let decoded = percent_decode_str(permissions).decode_utf8().unwrap();
        assert_eq!(
            serde_json::from_str::<Value>(&decoded).unwrap(),
            json!([
                { "key": "dns", "type": "edit" }, { "key": "zone", "type": "read" },
                { "key": "account_settings", "type": "read" },
            ])
        );
        assert_eq!(resources, "accountId=%2A&zoneId=all&name=LarOS");
    }

    #[test]
    fn connect_body_debug_hides_api_token() {
        let body: ConnectTunnelBody = serde_json::from_value(json!({"apiToken": "test-credential"})).unwrap();
        assert!(!format!("{body:?}").contains("test-credential"));
    }
}
