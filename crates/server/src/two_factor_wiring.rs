//! The two-factor feature's state, and the gate `Login` runs after a right password.

use std::sync::Arc;

use lar_api::two_factor::TwoFactorState;
use lar_application::two_factor::{
    BeginSetup, ConfirmSetup, FinishSignIn, GetTwoFactor, ListTwoFactorUsers, PendingSignIns,
    RenewRecoveryCodes, ResetTwoFactor, SecondFactorGate, TurnOffTwoFactor,
};
use lar_domain::auth::{Clock, PasswordHasher, SessionStore, TokenSource};
use lar_infrastructure::SqlitePool;
use lar_infrastructure::account::SqliteAccountStore;
use lar_infrastructure::two_factor::{SqliteTwoFactorStore, TotpCodes};

/// Name authenticator apps list LarOS accounts under.
const ISSUER: &str = "LarOS";

/// Builds the use cases; the gate and [`FinishSignIn`] share one set of pending sign-ins.
pub fn build(
    db: SqlitePool,
    hasher: Arc<dyn PasswordHasher>,
    sessions: Arc<dyn SessionStore>,
    clock: Arc<dyn Clock>,
    tokens: Arc<dyn TokenSource>,
) -> (TwoFactorState, SecondFactorGate) {
    let store = Arc::new(SqliteTwoFactorStore::new(db.clone()));
    let accounts = Arc::new(SqliteAccountStore::new(db));
    let codes = Arc::new(TotpCodes::new(ISSUER));
    let pending = PendingSignIns::default();
    let gate = SecondFactorGate::new(store.clone(), pending.clone(), tokens.clone(), clock.clone());
    let state = TwoFactorState {
        status: GetTwoFactor::new(store.clone()),
        begin: BeginSetup::new(store.clone(), codes.clone(), accounts.clone(), hasher.clone()),
        confirm: ConfirmSetup::new(store.clone(), codes.clone(), clock.clone()),
        turn_off: TurnOffTwoFactor::new(store.clone(), accounts.clone(), hasher.clone()),
        renew: RenewRecoveryCodes::new(store.clone(), codes.clone(), accounts, hasher),
        finish: FinishSignIn::new(pending, store.clone(), codes, sessions, clock, tokens),
        list_users: ListTwoFactorUsers::new(store.clone()),
        reset: ResetTwoFactor::new(store),
    };
    (state, gate)
}
