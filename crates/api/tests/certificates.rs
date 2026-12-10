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
    DisableLocalHttps, EnableLocalHttps, GetLocalCa, ListCertificates, LocalIssuer,
};
use lar_domain::DomainError;
use lar_domain::auth::{
    Clock, Credentials, Password, PasswordHasher, SessionStore, SessionToken, TokenSource, User,
    UserRepository, Username,
};
use lar_domain::certificates::{
    Certificate, CertificateAuthority, CertificateId, CertificateStore, KeyMaterial, LocalCa,
    NetworkIdentity, ServerCertRequest, ServingCertificates,
};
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
    async fn delete(&self, id: &CertificateId) -> Result<(), DomainError> {
        self.certs.lock().unwrap().remove(id.as_str());
        Ok(())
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
    let store = Arc::new(Store::default());
    let issuer = LocalIssuer::new(
        Arc::new(Authority),
        store.clone(),
        Arc::new(Serving),
        Arc::new(Network),
        Arc::new(FixedClock),
    );
    let state = CertificatesState {
        list: ListCertificates::new(store.clone()),
        enable_local: EnableLocalHttps::new(issuer),
        disable_local: DisableLocalHttps::new(store.clone(), Arc::new(Serving)),
        local_ca: GetLocalCa::new(store, Arc::new(Network)),
    };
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
    .layer(MockConnectInfo(SocketAddr::from(([192, 168, 0, 10], 50000))))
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
