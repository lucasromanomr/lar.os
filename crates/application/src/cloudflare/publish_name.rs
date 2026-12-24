//! DNS, ingress and persistence steps shared by Publish and app-address setup.

use lar_domain::DomainError;
use lar_domain::certificates::ApiToken;
use lar_domain::cloudflare::{
    NewIngress, NewPublication, Publication, PublicationStore, TunnelApi, TunnelToken,
};
use lar_domain::gateway::{Hostname, RouteId};

use super::publication_resources::delete_owned_dns;

pub(super) enum NameIngress<'a> {
    Replace,
    Create(&'a NewIngress),
}

#[derive(Default)]
pub(super) struct NameProgress {
    dns_record: Option<String>,
    ingress: bool,
    publication: Option<i64>,
}

pub(super) struct PublishName<'a> {
    pub api: &'a dyn TunnelApi,
    pub publications: &'a dyn PublicationStore,
    pub token: &'a ApiToken,
    pub tunnel: &'a TunnelToken,
    pub host: &'a Hostname,
    pub zone: &'a str,
    pub origin: &'a str,
    pub ingress: NameIngress<'a>,
}

impl PublishName<'_> {
    pub async fn apply(
        &self,
        create_dns: bool,
        route: Option<(RouteId, bool)>,
        progress: &mut NameProgress,
    ) -> Result<Publication, DomainError> {
        if create_dns {
            let target = self.tunnel.cname_target();
            progress.dns_record = Some(match self.ingress {
                NameIngress::Replace => {
                    self.api
                        .create_cname(self.token, self.zone, self.host.as_str(), &target)
                        .await?
                }
                NameIngress::Create(_) => {
                    self.api
                        .create_setup_cname(self.token, self.zone, self.host.as_str(), &target)
                        .await?
                }
            });
        }
        match self.ingress {
            NameIngress::Replace => {
                self.api
                    .add_ingress(self.token, self.tunnel, self.host.as_str(), self.origin)
                    .await?
            }
            NameIngress::Create(edit) => self.api.create_app_ingress(self.token, self.tunnel, edit).await?,
        }
        progress.ingress = true;
        let publication = self
            .publications
            .insert(NewPublication {
                hostname: self.host.clone(),
                zone_id: self.zone.to_owned(),
                dns_record_id: progress.dns_record.clone(),
                route_id: route.map(|(id, _)| id),
                created_route: route.is_some_and(|(_, created)| created),
            })
            .await?;
        progress.publication = Some(publication.id);
        Ok(publication)
    }

    pub async fn roll_back(&self, progress: NameProgress) {
        if let Some(publication) = progress.publication
            && self.publications.delete(publication).await.is_err()
        {
            tracing::error!("could not undo the new LarOS publication");
        }
        if progress.ingress {
            let result = match self.ingress {
                NameIngress::Replace => {
                    self.api
                        .remove_ingress(self.token, self.tunnel, self.host.as_str(), self.origin)
                        .await
                }
                NameIngress::Create(edit) => self.api.undo_app_ingress(self.token, self.tunnel, edit).await,
            };
            if let Err(error) = result
                && !matches!(error, DomainError::NotFound(_))
            {
                tracing::error!("could not undo the new LarOS ingress rule");
            }
        }
        if let Some(record) = progress.dns_record
            && delete_owned_dns(
                self.api,
                self.token,
                Some(self.tunnel),
                self.zone,
                &record,
                self.host.as_str(),
            )
            .await
            .is_err()
        {
            tracing::error!("could not undo the new LarOS DNS record");
        }
    }
}
