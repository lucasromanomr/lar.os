//! Session requirements for the Cloudflare API.

use super::*;

/// Auth ports with no users and no sessions: every protected request is anonymous.
pub(super) struct NoOne;

#[async_trait]
impl UserRepository for NoOne {
    async fn any_exists(&self) -> Result<bool, DomainError> {
        Ok(true)
    }
    async fn create_first(&self, _: &Username, _: &str) -> Result<User, DomainError> {
        Err(DomainError::Conflict("already set up".into()))
    }
    async fn find_credentials(&self, _: &Username) -> Result<Option<Credentials>, DomainError> {
        Ok(None)
    }
}

#[async_trait]
impl SessionStore for NoOne {
    async fn create(
        &self,
        _: &SessionToken,
        _: i64,
        _: SystemTime,
        _: SystemTime,
    ) -> Result<(), DomainError> {
        Ok(())
    }
    async fn find_user(&self, _: &SessionToken, _: SystemTime) -> Result<Option<User>, DomainError> {
        Ok(None)
    }
    async fn delete(&self, _: &SessionToken) -> Result<(), DomainError> {
        Ok(())
    }
}

#[async_trait]
impl PasswordHasher for NoOne {
    async fn hash(&self, _: &Password) -> Result<String, DomainError> {
        Ok(String::new())
    }
    async fn verify(&self, _: &str, _: Option<&str>) -> Result<bool, DomainError> {
        Ok(false)
    }
}

impl Clock for NoOne {
    fn now(&self) -> SystemTime {
        SystemTime::UNIX_EPOCH
    }
}

impl TokenSource for NoOne {
    fn new_token(&self) -> Result<SessionToken, DomainError> {
        Ok(SessionToken::from_bytes([1; 32]))
    }
}

#[tokio::test]
async fn needs_a_session() {
    let no = Arc::new(NoOne);
    let authenticate = Authenticate::new(no.clone(), no.clone());
    let auth = AuthState {
        status: GetAuthStatus::new(no.clone(), authenticate.clone()),
        setup: SetupAdmin::new(no.clone(), no.clone(), no.clone(), no.clone(), no.clone()),
        login: Login::new(no.clone(), no.clone(), no.clone(), no.clone(), no.clone()),
        logout: Logout::new(no),
        authenticate,
    };
    let World {
        app, connector, api, ..
    } = world();
    let app = protect(app, auth);
    for method in ["GET", "PUT", "DELETE"] {
        let (status, _) = send(&app, method, Some(json!({ "token": TOKEN }))).await;
        assert_eq!(status, StatusCode::UNAUTHORIZED, "{method}");
    }
    let body = Some(json!({ "hostname": "lar.example.com" }));
    let (status, _) = call(&app, "POST", "/api/v1/cloudflare/publications", body).await;
    assert_eq!(status, StatusCode::UNAUTHORIZED);
    let (status, _) = call(&app, "POST", "/api/v1/cloudflare/connect", Some(json!({}))).await;
    assert_eq!(status, StatusCode::UNAUTHORIZED);
    for (method, path) in [
        ("POST", "/api/v1/cloudflare/oauth/start"),
        ("POST", "/api/v1/cloudflare/oauth/finish"),
        ("DELETE", "/api/v1/cloudflare/oauth"),
    ] {
        assert_eq!(
            call(&app, method, path, Some(json!({}))).await.0,
            StatusCode::UNAUTHORIZED
        );
    }
    assert!(connector.0.lock().unwrap().is_none());
    assert!(api.0.lock().unwrap().is_empty());
}
