//! Composes existing test repositories into a directory snapshot.

use std::sync::Arc;

use async_trait::async_trait;
use lar_domain::DomainError;
use lar_domain::apps::{AppId, AppRepository};
use lar_domain::cloudflare::{
    AppAddressChange, AppAddressNames, AppAddressSettings, AppAddressSnapshot, AppAddressStore,
    PublicationStore,
};
use lar_domain::gateway::RouteRepository;

use super::{ResolveTunnelHost, publish::tests::World};

struct Names {
    settings: Arc<dyn AppAddressStore>,
    publications: Arc<dyn PublicationStore>,
    routes: Arc<dyn RouteRepository>,
    apps: Arc<dyn AppRepository>,
}

#[async_trait]
impl AppAddressNames for Names {
    async fn revision(&self) -> Result<i64, DomainError> {
        // The cached reader is called once per fixture. Settings checks use fresh reads.
        Ok(0)
    }

    async fn snapshot(&self) -> Result<AppAddressSnapshot, DomainError> {
        Ok(AppAddressSnapshot {
            settings: self.settings.load().await?,
            publications: self.publications.list().await?,
            routes: self.routes.list().await?,
            apps: self.apps.list().await?,
            ..Default::default()
        })
    }

    async fn change(
        &self,
        _: &AppId,
        _: &AppAddressChange,
        _: Option<&AppAddressSettings>,
        _: u16,
    ) -> Result<(), DomainError> {
        unreachable!("this fixture only reads from the directory")
    }
}

pub(super) fn resolver(w: &World, apps: Arc<dyn AppRepository>) -> ResolveTunnelHost {
    ResolveTunnelHost::new(
        Arc::new(Names {
            settings: w.addresses.clone(),
            publications: w.publications.clone(),
            routes: w.routes.clone(),
            apps,
        }),
        3000,
    )
}

#[tokio::test]
async fn a_hidden_app_still_blocks_a_colliding_automatic_address() {
    use super::ListAppPublicHosts;
    use super::app_address_tests::{CONFIRMED, enable, published};
    use crate::apps::fakes::{Repo, app};
    use lar_domain::cloudflare::AppAddressScope;
    use lar_domain::gateway::Hostname;
    use std::collections::BTreeSet;

    let (w, chosen, _) = published("lar.example.com").await;
    enable(&w)
        .execute(&chosen, None, None, false, CONFIRMED)
        .await
        .unwrap();
    let scope = AppAddressScope::new(chosen.clone(), Hostname::parse("example.com").unwrap()).unwrap();
    let hidden = "x".repeat(63);
    let collision = scope.app_hostname(&hidden).unwrap();
    let visible = collision.as_str().strip_suffix("-lar.example.com").unwrap();
    let list = ListAppPublicHosts::new(resolver(
        &w,
        Arc::new(Repo(vec![app(visible), app(&hidden), app("notes")])),
    ));
    let hosts = list
        .execute(&chosen, &BTreeSet::from([visible, "notes"]))
        .await
        .unwrap()
        .unwrap();
    assert!(!hosts.contains_key(visible));
    assert_eq!(hosts["notes"].host, scope.app_hostname("notes").unwrap());
}
