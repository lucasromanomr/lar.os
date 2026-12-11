//! The passkeys feature's state.

use std::sync::Arc;

use lar_api::passkeys::PasskeysState;
use lar_application::passkeys::{
    BeginPasskeySignIn, BeginRegistration, Ceremonies, DeletePasskey, FinishRegistration, ListPasskeys,
    PasskeySignIn,
};
use lar_domain::auth::{Clock, SessionStore, TokenSource};
use lar_infrastructure::SqlitePool;
use lar_infrastructure::passkeys::{SqlitePasskeyStore, WebauthnVerifier};

/// Builds the use cases; registration and sign-in share one set of pending ceremonies.
pub fn build(
    db: SqlitePool,
    sessions: Arc<dyn SessionStore>,
    clock: Arc<dyn Clock>,
    tokens: Arc<dyn TokenSource>,
) -> PasskeysState {
    let store = Arc::new(SqlitePasskeyStore::new(db));
    let verifier = Arc::new(WebauthnVerifier);
    let ceremonies = Ceremonies::default();
    PasskeysState {
        list: ListPasskeys::new(store.clone()),
        delete: DeletePasskey::new(store.clone()),
        begin_registration: BeginRegistration::new(
            store.clone(),
            ceremonies.clone(),
            tokens.clone(),
            clock.clone(),
        ),
        finish_registration: FinishRegistration::new(
            store.clone(),
            verifier.clone(),
            ceremonies.clone(),
            clock.clone(),
        ),
        begin_sign_in: BeginPasskeySignIn::new(ceremonies.clone(), tokens.clone(), clock.clone()),
        sign_in: PasskeySignIn::new(store, verifier, ceremonies, sessions, clock, tokens),
    }
}
