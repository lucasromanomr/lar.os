//! Credential lifecycle during a DNS-01 challenge.

use lar_domain::certificates::{AcmeSettingsStore, ApiToken};

use super::*;
use crate::certificates::fake::FakeAcmeStore;

#[derive(Default)]
struct Dns(Mutex<Vec<ApiToken>>);

#[async_trait]
impl DnsProvider for Dns {
    async fn verify(&self, _: &ApiToken) -> Result<(), DomainError> {
        Ok(())
    }

    async fn create_txt(&self, token: &ApiToken, _: &str, _: &str) -> Result<DnsRecordRef, DomainError> {
        self.0.lock().unwrap().push(token.clone());
        Ok(DnsRecordRef {
            zone_id: "zone".into(),
            record_id: "record".into(),
        })
    }

    async fn delete(&self, token: &ApiToken, _: &DnsRecordRef) -> Result<(), DomainError> {
        self.0.lock().unwrap().push(token.clone());
        Ok(())
    }

    async fn wait_for_txt(&self, _: &str, _: &str) -> Result<(), DomainError> {
        Ok(())
    }
}

#[tokio::test]
async fn dns_cleanup_uses_the_current_credential_after_rotation() {
    let settings = Arc::new(FakeAcmeStore::default());
    let dns = Arc::new(Dns::default());
    let responder = Responder::new(Http01Tokens::default(), dns.clone(), settings.clone());
    let first = ApiToken::parse("first-synthetic-api-token").unwrap();
    let second = ApiToken::parse("second-synthetic-api-token").unwrap();
    settings.save_cloudflare_token(&first).await.unwrap();
    responder
        .publish(&AcmeChallenge::Dns01 {
            name: "_acme-challenge.example.com".into(),
            value: "fixture".into(),
        })
        .await
        .unwrap();
    settings.save_cloudflare_token(&second).await.unwrap();
    responder.clean_up().await;
    assert_eq!(dns.0.lock().unwrap().as_slice(), [first, second]);
}
