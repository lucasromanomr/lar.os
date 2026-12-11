use sha2::{Digest, Sha256};

/// The change a token asked for, exactly: what is allowed is this request and no other.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HeldAction {
    /// `POST`, `PUT`, `PATCH`, `DELETE`.
    pub method: String,
    /// Path and query, as sent.
    pub path: String,
    /// The body, when it was text (JSON); shown to the person.
    pub body: Option<String>,
    digest: [u8; 32],
}

impl HeldAction {
    /// Longest body kept and shown.
    pub const MAX_BODY: usize = 64 * 1024;

    /// The action of a request; `body` is its raw bytes.
    pub fn new(method: &str, path: &str, body: &[u8]) -> Self {
        let mut hash = Sha256::new();
        hash.update(method.as_bytes());
        hash.update([0]);
        hash.update(path.as_bytes());
        hash.update([0]);
        hash.update(body);
        let text = (!body.is_empty()).then(|| String::from_utf8_lossy(body).into_owned());
        Self {
            method: method.to_owned(),
            path: path.to_owned(),
            body: text,
            digest: hash.finalize().into(),
        }
    }

    /// Rebuilds an action read back from storage.
    pub fn stored(method: String, path: String, body: Option<String>, digest: [u8; 32]) -> Self {
        Self {
            method,
            path,
            body,
            digest,
        }
    }

    /// Fingerprint of method, path and body: an approval fits only the same request.
    pub fn digest(&self) -> [u8; 32] {
        self.digest
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn any_change_makes_another_action() {
        let a = HeldAction::new("DELETE", "/api/v1/apps/jellyfin", b"");
        assert_eq!(
            a.digest(),
            HeldAction::new("DELETE", "/api/v1/apps/jellyfin", b"").digest()
        );
        assert_ne!(
            a.digest(),
            HeldAction::new("DELETE", "/api/v1/apps/immich", b"").digest()
        );
        assert_ne!(
            a.digest(),
            HeldAction::new("POST", "/api/v1/apps/jellyfin", b"").digest()
        );
        assert_ne!(
            HeldAction::new("POST", "/x", b"{\"a\":1}").digest(),
            HeldAction::new("POST", "/x", b"{\"a\":2}").digest()
        );
        assert_eq!(a.body, None);
    }
}
