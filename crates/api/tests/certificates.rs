#![allow(clippy::unwrap_used)] // test helpers: a panic is the failure report

use std::collections::HashMap;
use std::net::{IpAddr, SocketAddr};
use std::sync::{Arc, Mutex};
use std::time::{Duration, SystemTime};

use async_trait::async_trait;
use axum::body::Body;
use axum::extract::connect_info::MockConnectInfo;
use axum::http::{Request, StatusCode, header};
use http_body_util::BodyExt;
use lar_api::certificates::{self, CertificatesState};
use lar_api::protect;
use lar_application::auth::{Authenticate, GetAuthStatus, Login, Logout, SetupAdmin};
use lar_application::certificates::{
    AnswerHttpChallenge, ConfigureAcme, DisableLocalHttps, EnableLocalHttps, GetAcmeSettings, GetLocalCa,
    Http01Tokens, IssueAcmeCertificate, ListCertificates, LocalIssuer, SetCloudflareToken,
};
use lar_domain::DomainError;
use lar_domain::auth::{
    Clock, Credentials, Password, PasswordHasher, SessionStore, SessionToken, TokenSource, User,
    UserRepository, Username,
};
use lar_domain::certificates::{
    AcmeChallenge, AcmeClient, AcmeSettings, AcmeSettingsStore, ApiToken, Certificate, CertificateAuthority,
    CertificateId, CertificateStore, ChallengeResponder, DnsProvider, DnsRecordRef, Issued, KeyMaterial,
    LocalCa, NetworkIdentity, ServerCertRequest, ServingCertificates,
};
use lar_domain::cloudflare::{CloudflareCredential, CredentialStatus, SavedCredential};
use tower::ServiceExt;

// ---- fake ports -------------------------------------------------------------

struct FixedClock;
impl Clock for FixedClock {
    fn now(&self) -> SystemTime {
        SystemTime::UNIX_EPOCH + Duration::from_secs(1_800_000_000)
    }
}

struct Network;
impl NetworkIdentity for Network {
    fn hostname(&self) -> Result<String, DomainError> {
        Ok("lar".into())
    }
    fn addresses(&self) -> Result<Vec<IpAddr>, DomainError> {
        self.private_addresses()
    }

    fn private_addresses(&self) -> Result<Vec<IpAddr>, DomainError> {
        Ok(vec!["192.168.0.2".parse().unwrap()])
    }
}

struct Authority;
impl CertificateAuthority for Authority {
    fn create(&self, _: &str, _: SystemTime) -> Result<LocalCa, DomainError> {
        Ok(LocalCa {
            cert_pem: "pem".into(),
            key_pem: "SECRET-CA-KEY".into(),
            cert_der: vec![0x30, 0x82],
            fingerprint: [7; 32],
        })
    }
    fn issue(&self, _: &LocalCa, _: &ServerCertRequest) -> Result<KeyMaterial, DomainError> {
        Ok(KeyMaterial {
            chain_pem: "chain".into(),
            key_pem: "SECRET-KEY".into(),
        })
    }
}

#[derive(Default)]
struct Store {
    ca: Mutex<Option<LocalCa>>,
    certs: Mutex<HashMap<String, (Certificate, KeyMaterial)>>,
}

#[async_trait]
impl CertificateStore for Store {
    async fn load_ca(&self) -> Result<Option<LocalCa>, DomainError> {
        Ok(self.ca.lock().unwrap().clone())
    }
    async fn save_ca(&self, ca: &LocalCa) -> Result<(), DomainError> {
        *self.ca.lock().unwrap() = Some(ca.clone());
        Ok(())
    }
    async fn delete_ca(&self) -> Result<(), DomainError> {
        *self.ca.lock().unwrap() = None;
        Ok(())
    }
    async fn list(&self) -> Result<Vec<Certificate>, DomainError> {
        Ok(self
            .certs
            .lock()
            .unwrap()
            .values()
            .map(|(c, _)| c.clone())
            .collect())
    }
    async fn load(&self, id: &CertificateId) -> Result<Option<(Certificate, KeyMaterial)>, DomainError> {
        Ok(self.certs.lock().unwrap().get(id.as_str()).cloned())
    }
    async fn save(&self, c: &Certificate, m: &KeyMaterial) -> Result<(), DomainError> {
        self.certs
            .lock()
            .unwrap()
            .insert(c.id.to_string(), (c.clone(), m.clone()));
        Ok(())
    }
    async fn record(&self, c: &Certificate) -> Result<(), DomainError> {
        let mut certs = self.certs.lock().unwrap();
        let material = certs.get(c.id.as_str()).map_or_else(
            || KeyMaterial {
                chain_pem: String::new(),
                key_pem: String::new(),
            },
            |(_, m)| m.clone(),
        );
        certs.insert(c.id.to_string(), (c.clone(), material));
        Ok(())
    }
    async fn delete(&self, id: &CertificateId) -> Result<(), DomainError> {
        self.certs.lock().unwrap().remove(id.as_str());
        Ok(())
    }
}

#[derive(Default)]
struct AcmeStore {
    settings: Mutex<Option<AcmeSettings>>,
    token: Mutex<Option<ApiToken>>,
}

#[async_trait]
impl AcmeSettingsStore for AcmeStore {
    async fn load(&self) -> Result<Option<AcmeSettings>, DomainError> {
        Ok(self.settings.lock().unwrap().clone())
    }
    async fn save(&self, s: &AcmeSettings) -> Result<(), DomainError> {
        *self.settings.lock().unwrap() = Some(s.clone());
        Ok(())
    }
}

#[async_trait]
impl CloudflareCredential for AcmeStore {
    async fn token(&self) -> Result<Option<ApiToken>, DomainError> {
        Ok(self.token.lock().unwrap().clone())
    }
    async fn replace_key(&self, t: &ApiToken) -> Result<(), DomainError> {
        *self.token.lock().unwrap() = Some(t.clone());
        Ok(())
    }
    async fn forget(&self) -> Result<(), DomainError> {
        *self.token.lock().unwrap() = None;
        Ok(())
    }
    async fn status(&self) -> Result<CredentialStatus, DomainError> {
        Ok(self
            .token()
            .await?
            .map_or(SavedCredential::None, SavedCredential::ApiKey)
            .status())
    }
}

/// Accepts tokens that start with "good".
struct Dns;
#[async_trait]
impl DnsProvider for Dns {
    async fn verify(&self, t: &ApiToken) -> Result<(), DomainError> {
        if t.expose().starts_with("good") {
            Ok(())
        } else {
            Err(DomainError::Invalid("Cloudflare refused the token".into()))
        }
    }
    async fn create_txt(&self, _: &ApiToken, _: &str, _: &str) -> Result<DnsRecordRef, DomainError> {
        Ok(DnsRecordRef {
            zone_id: "z".into(),
            record_id: "r".into(),
        })
    }
    async fn delete(&self, _: &ApiToken, _: &DnsRecordRef) -> Result<(), DomainError> {
        Ok(())
    }
    async fn wait_for_txt(&self, _: &str, _: &str) -> Result<(), DomainError> {
        Ok(())
    }
}

/// Publishes one HTTP-01 proof and issues right away.
struct Acme;
#[async_trait]
impl AcmeClient for Acme {
    async fn issue(&self, _: &AcmeSettings, r: &dyn ChallengeResponder) -> Result<Issued, DomainError> {
        r.publish(&AcmeChallenge::Http01 {
            token: "tok".into(),
            key_authorization: "tok.thumb".into(),
        })
        .await?;
        r.wait_until_visible().await?;
        Ok(Issued {
            material: KeyMaterial {
                chain_pem: "chain".into(),
                key_pem: "SECRET-ACME-KEY".into(),
            },
            not_after: SystemTime::UNIX_EPOCH + Duration::from_secs(1_900_000_000),
        })
    }
}

struct Serving;
impl ServingCertificates for Serving {
    fn install(&self, _: &Certificate, _: &KeyMaterial) -> Result<(), DomainError> {
        Ok(())
    }
    fn remove(&self, _: &CertificateId) {}
}

/// One account `lucas` with a session already open under token [1; 32].
#[derive(Default)]
struct Accounts;

#[async_trait]
impl UserRepository for Accounts {
    async fn any_exists(&self) -> Result<bool, DomainError> {
        Ok(true)
    }
    async fn create_first(&self, _: &Username, _: &str) -> Result<User, DomainError> {
        Err(DomainError::Conflict("set up".into()))
    }
    async fn find_credentials(&self, _: &Username) -> Result<Option<Credentials>, DomainError> {
        Ok(None)
    }
}

#[async_trait]
impl SessionStore for Accounts {
    async fn create(
        &self,
        _: &SessionToken,
        _: i64,
        _: SystemTime,
        _: SystemTime,
    ) -> Result<(), DomainError> {
        Ok(())
    }
    async fn find_user(&self, t: &SessionToken, _: SystemTime) -> Result<Option<User>, DomainError> {
        Ok((t == &SessionToken::from_bytes([1; 32])).then(|| User {
            id: 1,
            username: Username::parse("lucas").unwrap(),
            role: lar_domain::auth::Role::Admin,
        }))
    }
    async fn delete(&self, _: &SessionToken) -> Result<(), DomainError> {
        Ok(())
    }
}

struct NoHasher;
#[async_trait]
impl PasswordHasher for NoHasher {
    async fn hash(&self, _: &Password) -> Result<String, DomainError> {
        Ok(String::new())
    }
    async fn verify(&self, _: &str, _: Option<&str>) -> Result<bool, DomainError> {
        Ok(false)
    }
}

struct NoTokens;
impl TokenSource for NoTokens {
    fn new_token(&self) -> Result<SessionToken, DomainError> {
        Ok(SessionToken::from_bytes([9; 32]))
    }
}

// ---- harness ----------------------------------------------------------------

const COOKIE: &str = "lar_session=AQEBAQEBAQEBAQEBAQEBAQEBAQEBAQEBAQEBAQEBAQE";

fn app() -> axum::Router {
    app_with(Http01Tokens::default())
}

fn app_with(http01: Http01Tokens) -> axum::Router {
    let store = Arc::new(Store::default());
    let acme_store = Arc::new(AcmeStore::default());
    let issue_acme = IssueAcmeCertificate::new(
        Arc::new(Acme),
        acme_store.clone(),
        store.clone(),
        Arc::new(Serving),
        Arc::new(Dns),
        http01.clone(),
        acme_store.clone(),
    );
    let issuer = LocalIssuer::new(
        Arc::new(Authority),
        store.clone(),
        Arc::new(Serving),
        Arc::new(Network),
        Arc::new(FixedClock),
    );
    let state = CertificatesState {
        list: ListCertificates::new(store.clone()),
        enable_local: EnableLocalHttps::new(issuer.clone()),
        disable_local: DisableLocalHttps::new(issuer),
        local_ca: GetLocalCa::new(store, Arc::new(Network)),
        acme_settings: GetAcmeSettings::new(acme_store.clone(), acme_store.clone()),
        configure_acme: ConfigureAcme::new(acme_store.clone(), acme_store.clone()),
        issue_acme,
        set_cloudflare_token: SetCloudflareToken::new(Arc::new(Dns), acme_store),
        answer_challenge: AnswerHttpChallenge::new(http01),
    };
    let challenges = certificates::challenge_routes(state.answer_challenge.clone());
    let accounts = Arc::new(Accounts);
    let clock = Arc::new(FixedClock);
    let authenticate = Authenticate::new(accounts.clone(), clock.clone());
    let auth = lar_api::auth::AuthState {
        status: GetAuthStatus::new(accounts.clone(), authenticate.clone()),
        setup: SetupAdmin::new(
            accounts.clone(),
            Arc::new(NoHasher),
            accounts.clone(),
            clock.clone(),
            Arc::new(NoTokens),
        ),
        login: Login::new(
            accounts.clone(),
            Arc::new(NoHasher),
            accounts.clone(),
            clock,
            Arc::new(NoTokens),
        ),
        logout: Logout::new(accounts),
        authenticate,
    };
    protect(
        axum::Router::new().nest("/api/v1/certificates", certificates::routes(state)),
        auth,
    )
    .merge(challenges)
    .layer(MockConnectInfo(SocketAddr::from(([192, 168, 0, 10], 50000))))
}

fn json(method: &str, uri: &str, body: &str) -> Request<Body> {
    Request::builder()
        .method(method)
        .uri(uri)
        .header(header::COOKIE, COOKIE)
        .header(header::CONTENT_TYPE, "application/json")
        .body(Body::from(body.to_owned()))
        .unwrap()
}

fn call(method: &str, uri: &str) -> Request<Body> {
    Request::builder()
        .method(method)
        .uri(uri)
        .header(header::COOKIE, COOKIE)
        .body(Body::empty())
        .unwrap()
}

async fn text(res: axum::response::Response) -> String {
    String::from_utf8(res.into_body().collect().await.unwrap().to_bytes().to_vec()).unwrap()
}

#[tokio::test]
async fn needs_a_session() {
    let req = Request::builder()
        .uri("/api/v1/certificates")
        .body(Body::empty())
        .unwrap();
    assert_eq!(
        app().oneshot(req).await.unwrap().status(),
        StatusCode::UNAUTHORIZED
    );
}

#[tokio::test]
async fn local_https_lifecycle() {
    let app = app();
    let missing = app
        .clone()
        .oneshot(call("GET", "/api/v1/certificates/local-ca.crt"))
        .await
        .unwrap();
    assert_eq!(missing.status(), StatusCode::NOT_FOUND);

    let res = app
        .clone()
        .oneshot(call("POST", "/api/v1/certificates/local"))
        .await
        .unwrap();
    assert_eq!(res.status(), StatusCode::OK);
    let body = text(res).await;
    assert!(
        body.contains(r#""source":"local""#) && body.contains(r#""status":"active""#),
        "{body}"
    );
    assert!(body.contains(r#""notAfter":"2027-"#), "{body}");
    assert!(!body.contains("SECRET"), "keys never leave the server: {body}");

    let list = text(
        app.clone()
            .oneshot(call("GET", "/api/v1/certificates"))
            .await
            .unwrap(),
    )
    .await;
    assert!(list.contains("192.168.0.2") && !list.contains("SECRET"), "{list}");

    let der = app
        .clone()
        .oneshot(call("GET", "/api/v1/certificates/local-ca.crt"))
        .await
        .unwrap();
    assert_eq!(der.headers()[header::CONTENT_TYPE], "application/x-x509-ca-cert");
    assert_eq!(
        der.into_body().collect().await.unwrap().to_bytes().as_ref(),
        [0x30, 0x82]
    );

    let profile = app
        .clone()
        .oneshot(call("GET", "/api/v1/certificates/local-ca.mobileconfig"))
        .await
        .unwrap();
    assert_eq!(
        profile.headers()[header::CONTENT_TYPE],
        "application/x-apple-aspen-config"
    );
    let xml = text(profile).await;
    assert!(
        xml.contains("com.apple.security.root") && !xml.contains("SECRET"),
        "{xml}"
    );

    let off = app
        .clone()
        .oneshot(call("DELETE", "/api/v1/certificates/local"))
        .await
        .unwrap();
    assert_eq!(off.status(), StatusCode::NO_CONTENT);
    let gone = app
        .oneshot(call("GET", "/api/v1/certificates/local-ca.mobileconfig"))
        .await
        .unwrap();
    assert_eq!(gone.status(), StatusCode::NOT_FOUND);
}

#[tokio::test]
async fn acme_setup_and_issue() {
    let app = app();
    let empty = text(
        app.clone()
            .oneshot(call("GET", "/api/v1/certificates/acme"))
            .await
            .unwrap(),
    )
    .await;
    assert!(empty.contains(r#""domain":null"#), "{empty}");

    // DNS-01 needs a Cloudflare token first.
    let dns = json(
        "PUT",
        "/api/v1/certificates/acme",
        r#"{"domain":"lar.example.com","method":"dns01"}"#,
    );
    assert_eq!(
        app.clone().oneshot(dns).await.unwrap().status(),
        StatusCode::BAD_REQUEST
    );

    let bad_token = json(
        "PUT",
        "/api/v1/certificates/dns/cloudflare",
        r#"{"token":"bad-token-0123456789abcdef"}"#,
    );
    assert_eq!(
        app.clone().oneshot(bad_token).await.unwrap().status(),
        StatusCode::BAD_REQUEST
    );
    let token = json(
        "PUT",
        "/api/v1/certificates/dns/cloudflare",
        r#"{"token":"good-token-0123456789abcdef"}"#,
    );
    assert_eq!(
        app.clone().oneshot(token).await.unwrap().status(),
        StatusCode::NO_CONTENT
    );

    let bad_domain = json(
        "PUT",
        "/api/v1/certificates/acme",
        r#"{"domain":"not a domain","method":"http01"}"#,
    );
    assert_eq!(
        app.clone().oneshot(bad_domain).await.unwrap().status(),
        StatusCode::BAD_REQUEST
    );
    let setup = json(
        "PUT",
        "/api/v1/certificates/acme",
        r#"{"domain":"lar.example.com","email":"me@example.com","method":"http01"}"#,
    );
    let saved = text(app.clone().oneshot(setup).await.unwrap()).await;
    assert!(
        saved.contains(r#""domain":"lar.example.com""#) && saved.contains(r#""cloudflareTokenSaved":true"#),
        "{saved}"
    );
    assert!(
        !saved.contains("good-token"),
        "the token never comes back: {saved}"
    );

    let issue = app
        .clone()
        .oneshot(call("POST", "/api/v1/certificates/acme/issue"))
        .await
        .unwrap();
    assert_eq!(issue.status(), StatusCode::ACCEPTED);
    let mut list = String::new();
    for _ in 0..50 {
        list = text(
            app.clone()
                .oneshot(call("GET", "/api/v1/certificates"))
                .await
                .unwrap(),
        )
        .await;
        if list.contains(r#""status":"active""#) {
            break;
        }
        tokio::time::sleep(Duration::from_millis(10)).await;
    }
    assert!(
        list.contains(r#""source":"acme""#) && list.contains(r#""status":"active""#),
        "{list}"
    );
    assert!(!list.contains("SECRET"), "{list}");
}

#[tokio::test]
async fn issuing_needs_a_domain() {
    let res = app()
        .oneshot(call("POST", "/api/v1/certificates/acme/issue"))
        .await
        .unwrap();
    assert_eq!(res.status(), StatusCode::BAD_REQUEST);
}

#[tokio::test]
async fn http01_proofs_are_public_but_only_for_pending_tokens() {
    let tokens = Http01Tokens::default();
    tokens.insert("tok", "tok.thumb");
    let app = app_with(tokens);
    let no_session = |uri: &str| Request::builder().uri(uri).body(Body::empty()).unwrap();

    let res = app
        .clone()
        .oneshot(no_session("/.well-known/acme-challenge/tok"))
        .await
        .unwrap();
    assert_eq!(res.status(), StatusCode::OK);
    assert_eq!(text(res).await, "tok.thumb");

    let res = app
        .oneshot(no_session("/.well-known/acme-challenge/other"))
        .await
        .unwrap();
    assert_eq!(res.status(), StatusCode::NOT_FOUND);
}
