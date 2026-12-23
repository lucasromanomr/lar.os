//! Use case: stop publishing a host name.

use std::sync::Arc;

use lar_domain::DomainError;
use lar_domain::certificates::AcmeSettingsStore;
use lar_domain::cloudflare::{AppAddressStore, PublicationStore, TunnelApi, TunnelStore};
use lar_domain::gateway::RouteRepository;

use super::{TunnelLock, publish::credentials};

/// Use case: take a publication down. Removes its ingress rule, plus the
/// `CNAME` and gateway route only when Lar created them. With no token or
/// tunnel saved any more, only what lives in Lar goes (route, stored entry).
#[derive(Clone)]
pub struct Unpublish {
    api: Arc<dyn TunnelApi>,
    tokens: Arc<dyn AcmeSettingsStore>,
    tunnels: Arc<dyn TunnelStore>,
    publications: Arc<dyn PublicationStore>,
    routes: Arc<dyn RouteRepository>,
    addresses: Arc<dyn AppAddressStore>,
    lock: TunnelLock,
}

impl std::fmt::Debug for Unpublish {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Unpublish").finish_non_exhaustive()
    }
}

impl Unpublish {
    /// Shares the tunnel lock so the chosen publication cannot disappear during activation.
    pub fn new(
        api: Arc<dyn TunnelApi>,
        tokens: Arc<dyn AcmeSettingsStore>,
        tunnels: Arc<dyn TunnelStore>,
        publications: Arc<dyn PublicationStore>,
        routes: Arc<dyn RouteRepository>,
        addresses: Arc<dyn AppAddressStore>,
        lock: TunnelLock,
    ) -> Self {
        Self {
            api,
            tokens,
            tunnels,
            publications,
            routes,
            addresses,
            lock,
        }
    }

    /// Removes a publication unless it is the active LarOS app-address name.
    pub async fn execute(&self, id: i64) -> Result<(), DomainError> {
        let _turn = self.lock.acquire().await;
        let publication = self
            .publications
            .list()
            .await?
            .into_iter()
            .find(|p| p.id == id)
            .ok_or_else(|| DomainError::NotFound(format!("publication {id}")))?;
        if self
            .addresses
            .load()
            .await?
            .is_some_and(|settings| settings.scope.laros_name() == &publication.hostname)
        {
            return Err(DomainError::conflict(
                "app_addresses_name_in_use",
                "turn off app addresses before removing the chosen LarOS name",
            )
            .with("host", &publication.hostname));
        }
        let host = publication.hostname.as_str();
        if let Ok((token, tunnel)) = credentials(&*self.tokens, &*self.tunnels).await {
            self.api.remove_ingress(&token, &tunnel, host).await?;
            if let Some(record) = &publication.dns_record_id {
                self.api
                    .delete_record(&token, &publication.zone_id, record)
                    .await?;
            }
        }
        if let (Some(route), true) = (publication.route_id, publication.created_route) {
            match self.routes.delete(route).await {
                Ok(()) | Err(DomainError::NotFound(_)) => {}
                Err(e) => return Err(e),
            }
        }
        self.publications.delete(id).await
    }
}

#[cfg(test)]
mod tests {
    use lar_domain::gateway::{NewRoute, Upstream};

    use super::super::publish::PublishRequest;
    use super::super::publish::tests::{World, host, world};
    use super::*;

    fn unpublish(w: &World) -> Unpublish {
        Unpublish::new(
            w.api.clone(),
            w.tokens.clone(),
            w.tunnels.clone(),
            w.publications.clone(),
            w.routes.clone(),
            w.addresses.clone(),
            w.lock.clone(),
        )
    }

    #[tokio::test]
    async fn protects_the_chosen_name_until_app_addresses_are_off() {
        use super::super::app_address_tests::{CONFIRMED, disable, enable, published};

        let (w, chosen, id) = published("lar.example.com").await;
        enable(&w)
            .execute(&chosen, None, None, false, CONFIRMED)
            .await
            .unwrap();
        let error = unpublish(&w).execute(id).await.unwrap_err();
        assert_eq!(error.code(), Some("app_addresses_name_in_use"));
        assert_eq!(w.publications.list().await.unwrap()[0].hostname, chosen);
        assert_eq!(w.api.record_names(), ["lar.example.com", "*.example.com"]);
        disable(&w).execute(false).await.unwrap();
        unpublish(&w).execute(id).await.unwrap();
    }

    #[tokio::test]
    async fn removes_exactly_what_publishing_created() {
        let w = world();
        let app = w
            .routes
            .insert(NewRoute {
                hostname: host("app.lar.local"),
                target: Upstream::parse("http://127.0.0.1:8080").unwrap(),
                gate: true,
                app_id: None,
            })
            .await
            .unwrap();
        let p = w
            .publish()
            .execute(PublishRequest {
                hostname: host("app.example.com"),
                route_id: Some(app.id),
            })
            .await
            .unwrap();
        unpublish(&w).execute(p.id).await.unwrap();
        assert_eq!(w.routes.all(), vec![app]);
        assert!(w.api.record_names().is_empty());
        assert!(w.api.ingress.lock().unwrap().is_empty());
        assert!(w.publications.0.lock().unwrap().is_empty());
        assert!(matches!(
            unpublish(&w).execute(p.id).await,
            Err(DomainError::NotFound(_))
        ));
    }

    #[tokio::test]
    async fn without_a_tunnel_only_the_local_side_goes() {
        let w = world();
        let p = w
            .publish()
            .execute(PublishRequest {
                hostname: host("lar.example.com"),
                route_id: None,
            })
            .await
            .unwrap();
        *w.tunnels.0.lock().unwrap() = None;
        unpublish(&w).execute(p.id).await.unwrap();
        assert!(w.publications.0.lock().unwrap().is_empty());
        assert_eq!(w.api.record_names(), vec!["lar.example.com".to_owned()]);
    }
}
