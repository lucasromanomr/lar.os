//! Personal API tokens: how agents, scripts and integrations (an MCP client, Home Assistant,
//! a shell script) call the LarOS API without a browser session. Each token belongs to one
//! account, acts with that account's role, and is narrowed further by its [`ApiTokenScope`].

mod api_token;
mod api_token_store;
mod lifetime;
mod scope;
mod secret;
mod token_name;

pub use api_token::{ApiToken, ApiTokenGrant, ApiTokenOptions, NewApiToken};
pub use api_token_store::ApiTokenStore;
pub use lifetime::ApiTokenLifetime;
pub use scope::ApiTokenScope;
pub use secret::ApiTokenSecret;
pub use token_name::ApiTokenName;

/// How many tokens one account may hold, expired ones included.
pub const MAX_TOKENS_PER_USER: usize = 50;
