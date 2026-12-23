//! Publishes and removes ACME proofs (HTTP-01 tokens, DNS-01 TXT records).

use std::sync::{Arc, Mutex, PoisonError};

use async_trait::async_trait;
use lar_domain::DomainError;
use lar_domain::certificates::{AcmeChallenge, ChallengeResponder, DnsProvider, DnsRecordRef};

use lar_domain::cloudflare::CloudflareCredential;

use super::Http01Tokens;

/// Publishes ACME proofs for one order: HTTP-01 tokens in memory (served by the
/// gateway on port 80), DNS-01 records through the DNS provider. Remembers what
/// it published so `clean_up` removes exactly that.
pub(super) struct Responder {
    pub tokens: Http01Tokens,
    pub dns: Arc<dyn DnsProvider>,
    credential: Arc<dyn CloudflareCredential>,
    published: Mutex<Vec<Published>>,
}

enum Published {
    Token(String),
    Record {
        name: String,
        value: String,
        record: DnsRecordRef,
    },
}

impl Responder {
    pub fn new(
        tokens: Http01Tokens,
        dns: Arc<dyn DnsProvider>,
        credential: Arc<dyn CloudflareCredential>,
    ) -> Self {
        Self {
            tokens,
            dns,
            credential,
            published: Mutex::default(),
        }
    }

    fn published(&self) -> std::sync::MutexGuard<'_, Vec<Published>> {
        self.published.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

#[async_trait]
impl ChallengeResponder for Responder {
    async fn publish(&self, challenge: &AcmeChallenge) -> Result<(), DomainError> {
        match challenge {
            AcmeChallenge::Http01 {
                token,
                key_authorization,
            } => {
                self.tokens.insert(token, key_authorization);
                self.published().push(Published::Token(token.clone()));
            }
            AcmeChallenge::Dns01 { name, value } => {
                let token = self
                    .credential
                    .token()
                    .await?
                    .ok_or_else(|| DomainError::Invalid("no Cloudflare API token saved".into()))?;
                let record = self.dns.create_txt(&token, name, value).await?;
                self.published().push(Published::Record {
                    name: name.clone(),
                    value: value.clone(),
                    record,
                });
            }
        }
        Ok(())
    }

    async fn wait_until_visible(&self) -> Result<(), DomainError> {
        let records: Vec<(String, String)> = self
            .published()
            .iter()
            .filter_map(|p| match p {
                Published::Record { name, value, .. } => Some((name.clone(), value.clone())),
                Published::Token(_) => None,
            })
            .collect();
        for (name, value) in records {
            self.dns.wait_for_txt(&name, &value).await?;
        }
        Ok(())
    }

    async fn clean_up(&self) {
        let published = std::mem::take(&mut *self.published());
        for item in published {
            match item {
                Published::Token(token) => self.tokens.remove(&token),
                Published::Record { record, .. } => {
                    if let Ok(Some(token)) = self.credential.token().await {
                        // Best effort: a leftover TXT record is harmless and the owner can delete it.
                        let _ = self.dns.delete(&token, &record).await;
                    }
                }
            }
        }
    }
}

#[cfg(test)]
#[path = "responder_tests.rs"]
mod tests;
