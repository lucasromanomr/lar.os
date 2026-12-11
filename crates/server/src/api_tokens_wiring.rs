//! The API tokens feature's state: personal tokens for agents and integrations.

use std::sync::Arc;

use lar_api::api_tokens::ApiTokensState;
use lar_application::api_tokens::{
    AuthenticateApiToken, CreateApiToken, ListApiTokens, RevokeApiToken, SetApiTokenOptions,
};
use lar_domain::auth::{Clock, TokenSource};
use lar_infrastructure::SqlitePool;
use lar_infrastructure::api_tokens::SqliteApiTokenStore;

/// Builds the use cases over the database.
pub fn build(db: SqlitePool, random: Arc<dyn TokenSource>, clock: Arc<dyn Clock>) -> ApiTokensState {
    let store = Arc::new(SqliteApiTokenStore::new(db));
    ApiTokensState {
        list: ListApiTokens::new(store.clone()),
        create: CreateApiToken::new(store.clone(), random, clock.clone()),
        revoke: RevokeApiToken::new(store.clone()),
        set_options: SetApiTokenOptions::new(store.clone()),
        authenticate: AuthenticateApiToken::new(store, clock),
    }
}
