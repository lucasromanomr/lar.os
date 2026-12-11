//! Use case: turn Tailscale on (sign in when needed) with the owner's options,
//! and remember them so it can be turned back on later with one tap.

use std::sync::Arc;

use lar_domain::DomainError;
use lar_domain::tailscale::{AuthKey, TailscaleClient, TailscaleSettingsStore, TailscaleState, UpOptions};

/// Use case: bring the server onto the tailnet. With an auth key it signs in
/// directly; without one the sign-in link appears in the status, unless a key
/// was kept from before and the server needs to sign in again.
#[derive(Clone)]
pub struct ConnectTailscale {
    client: Arc<dyn TailscaleClient>,
    settings: Arc<dyn TailscaleSettingsStore>,
}

impl std::fmt::Debug for ConnectTailscale {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("ConnectTailscale").finish_non_exhaustive()
    }
}

impl ConnectTailscale {
    pub fn new(client: Arc<dyn TailscaleClient>, settings: Arc<dyn TailscaleSettingsStore>) -> Self {
        Self { client, settings }
    }

    /// Runs `up` with `options` and, once it worked, keeps them. A key typed
    /// now is kept only when `remember_key` is set (and replaces or, unset,
    /// drops the kept one); with no key typed the kept key stays.
    pub async fn execute(&self, options: &UpOptions, remember_key: bool) -> Result<(), DomainError> {
        let state = super::require_service(self.client.as_ref()).await?;
        let kept = self.settings.load().await?.and_then(|s| s.auth_key);
        let mut run = options.clone();
        // A kept key only matters when the server must sign in again; a node
        // that is still signed in ignores it anyway, so it is not handed out.
        if run.auth_key.is_none() && state == TailscaleState::NeedsLogin {
            run.auth_key.clone_from(&kept);
        }
        self.client.up(&run).await?;
        let mut keep = options.clone();
        keep.auth_key = key_to_keep(options.auth_key.as_ref(), remember_key, kept);
        self.settings.save(&keep).await
    }
}

/// The key kept after a successful `up`: a typed key when the owner asked to
/// keep it, nothing when they typed one and said no, the old one otherwise.
fn key_to_keep(typed: Option<&AuthKey>, remember: bool, kept: Option<AuthKey>) -> Option<AuthKey> {
    match typed {
        Some(key) if remember => Some(key.clone()),
        Some(_) => None,
        None => kept,
    }
}

#[cfg(test)]
mod tests {
    use lar_domain::tailscale::TailscaleState;

    use super::super::fake::{FakeClient, MemorySettings};
    use super::*;

    fn key(raw: &str) -> AuthKey {
        AuthKey::parse(raw).unwrap()
    }

    #[tokio::test]
    async fn passes_the_options_through_and_keeps_them() {
        let fake = FakeClient::new(TailscaleState::NeedsLogin);
        let settings = Arc::new(MemorySettings::default());
        let options = UpOptions {
            auth_key: Some(key("tskey-auth-k123-ABCdef456")),
            ssh: true,
            ..UpOptions::default()
        };
        ConnectTailscale::new(Arc::new(fake.clone()), settings.clone())
            .execute(&options, true)
            .await
            .unwrap();
        assert_eq!(fake.calls(), ["up ssh=true key=true"]);
        let saved = settings.get().unwrap();
        assert!(saved.ssh);
        assert_eq!(saved.auth_key, options.auth_key);
    }

    #[tokio::test]
    async fn signs_in_again_with_the_kept_key() {
        let fake = FakeClient::new(TailscaleState::NeedsLogin);
        let settings = Arc::new(MemorySettings::with_key("tskey-auth-k123-ABCdef456"));
        let connect = ConnectTailscale::new(Arc::new(fake.clone()), settings.clone());
        connect.execute(&UpOptions::default(), false).await.unwrap();
        // Still signed in (stopped): the kept key is not handed out.
        fake.status.lock().unwrap().state = TailscaleState::Stopped;
        connect.execute(&UpOptions::default(), false).await.unwrap();
        assert_eq!(fake.calls(), ["up ssh=false key=true", "up ssh=false key=false"]);
        assert!(settings.get().unwrap().auth_key.is_some(), "kept");
    }

    #[test]
    fn which_key_is_kept() {
        let typed = key("tskey-auth-new-ABCdef456");
        let old = Some(key("tskey-auth-old-ABCdef456"));
        assert_eq!(key_to_keep(Some(&typed), true, old.clone()), Some(typed.clone()));
        assert_eq!(key_to_keep(Some(&typed), false, old.clone()), None);
        assert_eq!(key_to_keep(None, false, old.clone()), old);
        assert_eq!(key_to_keep(None, true, None), None);
    }

    #[tokio::test]
    async fn keeps_nothing_when_the_client_is_missing() {
        let fake = FakeClient::new(TailscaleState::NotInstalled);
        let settings = Arc::new(MemorySettings::default());
        let e = ConnectTailscale::new(Arc::new(fake.clone()), settings.clone())
            .execute(&UpOptions::default(), true)
            .await
            .unwrap_err();
        assert!(matches!(e, DomainError::Invalid(_)));
        assert!(fake.calls().is_empty());
        assert!(settings.get().is_none());
    }
}
