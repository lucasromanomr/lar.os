//! The stored preview and exact fingerprint of a request awaiting approval.

use sha2::{Digest, Sha256};

use super::redaction;

/// The redacted preview of a change and the fingerprint of the original request.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HeldAction {
    /// `POST`, `PUT`, `PATCH`, `DELETE`.
    pub method: String,
    /// Path and query with credential values redacted.
    pub path: String,
    /// Redacted preview of a non-empty body, shown to the person.
    pub body: Option<String>,
    digest: [u8; 32],
    completeness: redaction::Completeness,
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
        let digest = hash.finalize().into();
        let (target, valid_target) = redaction::path(path);
        let (body, completeness) = redaction::body(method, path, body);
        Self {
            method: method.to_owned(),
            path: target,
            body,
            digest,
            completeness: if valid_target {
                completeness
            } else {
                redaction::Completeness::Incomplete
            },
        }
    }

    /// Rebuilds an action read back from storage.
    pub fn stored(method: String, path: String, body: Option<String>, digest: [u8; 32]) -> Self {
        Self {
            method,
            path,
            body,
            digest,
            completeness: redaction::Completeness::Incomplete,
        }
    }

    /// Whether a fresh request can be shown well enough to hold or spend an approval.
    /// Sensitive changes carrying a structured body also need a readable JSON preview.
    pub fn is_previewable(&self, sensitive: bool) -> bool {
        match self.completeness {
            redaction::Completeness::Complete => true,
            redaction::Completeness::SensitiveIncomplete => !sensitive,
            redaction::Completeness::Incomplete => false,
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

    #[test]
    fn fingerprint_retains_the_original_format_after_redaction() {
        let target = "/api/v1/network/confirm?token=query-fixture";
        let body = br#"{ "token": "body-fixture" }"#;
        let encoded = b"POST\0/api/v1/network/confirm?token=query-fixture\0{ \"token\": \"body-fixture\" }";
        let expected: [u8; 32] = Sha256::digest(encoded).into();
        let action = HeldAction::new("POST", target, body);
        assert_eq!(action.digest(), expected);
        assert_eq!(action.path, "/api/v1/network/confirm?token=[hidden]");
        assert_eq!(action.body.as_deref(), Some(r#"{"token":"[hidden]"}"#));
    }
}
