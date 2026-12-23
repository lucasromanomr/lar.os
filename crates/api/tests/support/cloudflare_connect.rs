//! Connect API tests and the Cloudflare administration half of the route fake.

use std::net::IpAddr;
use std::time::Duration;

use axum::{Extension, middleware};
use lar_domain::auth::Role;
use lar_domain::cloudflare::{AccountTunnel, AccountZone, TunnelAccount, TunnelAdmin};
use lar_domain::system::AddressProbe;
use tokio::sync::Notify;

use super::*;

const CONNECT: &str = "/api/v1/cloudflare/connect";
const REMOTE_DELETE: &str = "/api/v1/cloudflare/tunnel?deleteOnCloudflare=true";

#[derive(Default)]
pub(super) struct Pause {
    entered: Notify,
    resume: Notify,
}

async fn pause(api: &Api) {
    let pause = api.2.lock().unwrap().clone();
    if let Some(pause) = pause {
        pause.entered.notify_one();
        pause.resume.notified().await;
    }
}

pub(super) struct Addresses;

#[async_trait]
impl AddressProbe for Addresses {
    async fn hostname(&self) -> Result<String, DomainError> {
        Ok("example.com".into())
    }
    async fn interface_ips(&self) -> Result<Vec<IpAddr>, DomainError> {
        Ok(Vec::new())
    }
}

#[async_trait]
impl TunnelAdmin for Api {
    async fn zones(&self, token: &ApiToken, _: Option<&str>) -> Result<Vec<AccountZone>, DomainError> {
        if token.expose() == super::oauth::DISCOVERY_FAILURE {
            return Err(DomainError::Unavailable("test provider"));
        }
        Ok(["acc", "other"]
            .into_iter()
            .map(|id| AccountZone {
                id: format!("{id}zone"),
                account: Some(TunnelAccount {
                    id: id.into(),
                    name: id.into(),
                }),
                active: true,
            })
            .collect())
    }
    async fn accounts(&self, _: &ApiToken) -> Result<Vec<TunnelAccount>, DomainError> {
        unreachable!()
    }
    async fn check_dns(&self, _: &ApiToken, _: &str) -> Result<(), DomainError> {
        Ok(())
    }
    async fn check_tunnel(&self, token: &ApiToken, _: &str, _: &str) -> Result<(), DomainError> {
        if token.expose() == super::oauth::WRONG_ACCOUNT {
            return Err(DomainError::forbidden_rule(
                "cloudflare_tunnel_unreadable",
                "the saved tunnel is not available",
            ));
        }
        Ok(())
    }
    async fn tunnels(&self, _: &ApiToken, _: &str) -> Result<Vec<AccountTunnel>, DomainError> {
        Ok(vec![AccountTunnel {
            id: ID.into(),
            name: "existing".into(),
            managed_locally: false,
            connector_running: true,
        }])
    }
    async fn ingress(&self, _: &ApiToken, _: &str, _: &str) -> Result<Vec<(String, String)>, DomainError> {
        Ok(vec![("laros.example.com".into(), "http://127.0.0.1:3000".into())])
    }
    async fn create(&self, _: &ApiToken, _: &str, _: &str) -> Result<Option<String>, DomainError> {
        self.log("create".into());
        pause(self).await;
        Ok(Some(ID.into()))
    }
    async fn connector_token(&self, _: &ApiToken, _: &str, _: &str) -> Result<TunnelToken, DomainError> {
        TunnelToken::parse(TOKEN)
    }
    async fn clean_connections(&self, _: &ApiToken, _: &str, _: &str) -> Result<(), DomainError> {
        self.log("clean".into());
        Ok(())
    }
    async fn delete(&self, _: &ApiToken, _: &str, _: &str) -> Result<(), DomainError> {
        self.log("delete".into());
        pause(self).await;
        Ok(())
    }
}

#[tokio::test]
async fn connect_returns_choices_and_reuses_a_tunnel_without_owning_it() {
    let w = world();
    let (status, body) = call(&w.app, "POST", CONNECT, Some(json!({}))).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(
        serde_json::from_str::<Value>(&body).unwrap(),
        json!({
            "kind": "chooseAccount", "accounts": [{"id":"acc","name":"acc"},{"id":"other","name":"other"}]
        })
    );
    let (_, body) = call(&w.app, "POST", CONNECT, Some(json!({"accountId":"acc"}))).await;
    assert_eq!(
        serde_json::from_str::<Value>(&body).unwrap(),
        json!({
            "kind": "chooseTunnel", "tunnels": [{
                "id": ID, "name": "existing", "hostnames": ["laros.example.com"],
                "connectorRunning": true, "managedLocally": false
            }]
        })
    );
    let (status, body) = call(&w.app, "POST", CONNECT, Some(json!({
        "apiToken": "synthetic-api-token-for-tests", "accountId":"acc", "choice":{"kind":"use","tunnelId":ID}
    }))).await;
    assert_eq!(status, StatusCode::OK);
    assert!(!body.contains(TOKEN) && !body.contains("synthetic-api-token-for-tests"));
    let value = serde_json::from_str::<Value>(&body).unwrap();
    assert_eq!(value["kind"], "connected");
    assert_eq!(value["tunnel"]["createdByLaros"], false);
    assert_eq!(value["tunnel"]["accountName"], "acc");
    assert_eq!(value["tunnel"]["tunnelName"], "LarOS Home");
    let (status, body) = call(&w.app, "DELETE", REMOTE_DELETE, None).await;
    assert_eq!(status, StatusCode::CONFLICT);
    assert_eq!(
        serde_json::from_str::<Value>(&body).unwrap()["code"],
        "cloudflare_tunnel_not_ours"
    );
    assert!(w.api.0.lock().unwrap().is_empty());
}

#[tokio::test]
async fn cloudflare_delete_query_removes_a_laros_created_tunnel() {
    let w = world();
    let (status, body) = call(
        &w.app,
        "POST",
        CONNECT,
        Some(json!({
            "accountId":"acc", "choice":{"kind":"create"}
        })),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(
        serde_json::from_str::<Value>(&body).unwrap()["tunnel"]["createdByLaros"],
        true
    );
    assert_eq!(
        call(&w.app, "DELETE", REMOTE_DELETE, None).await.0,
        StatusCode::NO_CONTENT
    );
    assert_eq!(w.api.0.lock().unwrap().as_slice(), ["create", "clean", "delete"]);
}

#[tokio::test]
async fn member_cannot_connect_or_delete_a_laros_created_tunnel() {
    let w = world();
    let created = call(
        &w.app,
        "POST",
        CONNECT,
        Some(json!({
            "accountId":"acc", "choice":{"kind":"create"}
        })),
    )
    .await;
    assert_eq!(created.0, StatusCode::OK);
    let member = User {
        id: 9,
        username: Username::parse("member").unwrap(),
        role: Role::Member,
    };
    let app = w
        .app
        .clone()
        .route_layer(middleware::from_fn(lar_api::auth::limit_members))
        .layer(Extension(member));
    for (method, path, body) in [
        ("POST", CONNECT, Some(json!({}))),
        ("DELETE", REMOTE_DELETE, None),
    ] {
        let (status, body) = call(&app, method, path, body).await;
        assert_eq!(status, StatusCode::FORBIDDEN);
        assert_eq!(serde_json::from_str::<Value>(&body).unwrap()["code"], "forbidden");
    }
    assert_eq!(w.api.0.lock().unwrap().as_slice(), ["create"]);
    assert!(w.trust.cloudflare());
}

#[tokio::test]
async fn trial_blocks_connect_and_allows_local_disconnect() {
    let trial = lar_api::trial::guard(world().app);
    let (status, body) = call(&trial, "POST", CONNECT, Some(json!({}))).await;
    assert_eq!(status, StatusCode::FORBIDDEN);
    assert_eq!(
        serde_json::from_str::<Value>(&body).unwrap()["code"],
        "trial_mode"
    );
    assert_eq!(send(&trial, "DELETE", None).await.0, StatusCode::NO_CONTENT);
}

#[tokio::test]
async fn malformed_json_never_echoes_credential_text() {
    let w = world();
    let (status, body) = call(
        &w.app,
        "POST",
        CONNECT,
        Some(json!("synthetic-api-token-for-tests")),
    )
    .await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
    assert!(!body.contains("synthetic-api-token-for-tests"));
}

#[tokio::test]
async fn connect_and_remove_complete_after_the_client_leaves() {
    let w = world();
    let create = Some(json!({"accountId":"acc", "choice":{"kind":"create"}}));
    for (method, path, input, configured) in [
        ("POST", CONNECT, create, true),
        ("DELETE", REMOTE_DELETE, None, false),
    ] {
        let pause = Arc::new(Pause::default());
        *w.api.2.lock().unwrap() = Some(pause.clone());
        let mut connection = Box::pin(call(&w.app, method, path, input));
        tokio::time::timeout(Duration::from_secs(2), async {
            tokio::select! {
                () = pause.entered.notified() => {}
                _ = &mut connection => panic!("the request returned before reaching Cloudflare"),
            }
        })
        .await
        .unwrap();
        drop(connection);
        pause.resume.notify_one();
        tokio::time::timeout(Duration::from_secs(2), async {
            loop {
                let (status, body) = send(&w.app, "GET", None).await;
                assert_eq!(status, StatusCode::OK);
                if serde_json::from_str::<Value>(&body).unwrap()["configured"] == configured {
                    break;
                }
                tokio::time::sleep(Duration::from_millis(1)).await;
            }
        })
        .await
        .unwrap();
    }
}

#[tokio::test]
async fn get_tunnel_answers_while_connect_holds_the_tunnel_lock() {
    let w = world();
    let pause = Arc::new(Pause::default());
    *w.api.2.lock().unwrap() = Some(pause.clone());
    let mut connect = Box::pin(call(
        &w.app,
        "POST",
        CONNECT,
        Some(json!({"accountId":"acc", "choice":{"kind":"create"}})),
    ));
    tokio::time::timeout(Duration::from_secs(2), async {
        tokio::select! {
            () = pause.entered.notified() => {}
            _ = &mut connect => panic!("connect returned before pausing with the tunnel lock"),
        }
    })
    .await
    .unwrap();

    let (status, body) = tokio::time::timeout(Duration::from_secs(2), send(&w.app, "GET", None))
        .await
        .expect("the overview should answer while connect is still paused");
    assert_eq!(status, StatusCode::OK);
    assert_eq!(serde_json::from_str::<Value>(&body).unwrap()["configured"], false);

    pause.resume.notify_one();
    assert_eq!(connect.await.0, StatusCode::OK);
}
