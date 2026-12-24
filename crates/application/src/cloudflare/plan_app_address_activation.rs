//! Read-only preparation for app-address activation.

use std::net::IpAddr;

use lar_domain::DomainError;
use lar_domain::certificates::ApiToken;
use lar_domain::cloudflare::{
    AppAddressScope, AppAddressSettings, IngressRule, IngressSnapshot, NewIngress, Publication, TunnelToken,
    is_laros_origin, names_host, unpublished_origin_names, zone_for,
};
use lar_domain::gateway::Hostname;

use super::AppAddressConsent;
use super::app_address_adoption::AdoptAppAddress;

pub(super) struct ActivationPlan {
    pub settings: AppAddressSettings,
    pub adoption: Option<IngressSnapshot>,
    pub create: Option<(NewIngress, bool)>,
    pub create_wildcard_dns: bool,
}

pub(super) async fn prepare(
    adopt: &AdoptAppAddress,
    token: &ApiToken,
    tunnel: &TunnelToken,
    chosen: &Hostname,
    request_host: Option<&Hostname>,
    consent: AppAddressConsent,
) -> Result<ActivationPlan, DomainError> {
    let remote = &adopt.remote;
    let publications = adopt.publications.list().await?;
    let rules = remote.api.ingress(token, tunnel).await?;
    let ips = remote.network.addresses()?;
    let points_to_laros = |rule: &IngressRule| is_laros_origin(&rule.service, remote.http_port(), &ips);
    if let Some(host) = request_host.filter(|host| *host != chosen)
        && rules
            .iter()
            .any(|rule| names_host(rule, host) && points_to_laros(rule))
    {
        return Err(use_chosen_name(host, chosen));
    }

    let publication = publications.iter().find(|p| &p.hostname == chosen);
    let has_ingress = rules.iter().any(|rule| names_host(rule, chosen));
    let create = consent.create_name && publication.is_none() && !has_ingress;
    let adoption = if let Some(publication) = publication {
        if publication.route_id.is_some() {
            return Err(if consent.create_name {
                ingress_taken(chosen)
            } else {
                unknown_name()
            });
        }
        None
    } else if create {
        if !remote.supports_loopback() {
            return Err(DomainError::conflict(
                "app_addresses_http_loopback_unavailable",
                "the LarOS HTTP listener must accept loopback connections before publishing this name",
            ));
        }
        None
    } else {
        if consent.create_name
            && !rules
                .iter()
                .any(|rule| names_host(rule, chosen) && points_to_laros(rule))
        {
            return Err(ingress_taken(chosen));
        }
        let candidate = adoption_candidate(&rules, chosen, remote.http_port(), &ips)?;
        if !consent.change_ingress {
            return Err(DomainError::invalid(
                "app_addresses_adoption_confirmation_required",
                "confirm that the existing Cloudflare ingress rule will be changed",
            )
            .with("host", chosen));
        }
        Some(candidate)
    };
    let zones = remote.api.setup_zones(token).await?;
    let zone = match publication {
        Some(p) => zones.iter().find(|z| z.id == p.zone_id),
        None => zone_for(chosen.as_str(), &zones),
    }
    .ok_or_else(|| {
        DomainError::invalid(
            "app_addresses_zone_unavailable",
            "the Cloudflare token cannot access the LarOS name's zone",
        )
    })?;
    let zone_name = Hostname::parse(&zone.name)?;
    let scope = if consent.create_name {
        setup_scope(chosen.clone(), zone_name)?
    } else {
        AppAddressScope::new(chosen.clone(), zone_name)?
    };
    check_other_names(&scope, &rules, &publications, remote.http_port(), &ips)?;
    if let Some(rule) = adoption {
        adopt.check(token, tunnel, chosen, &zone.id, rule).await?;
    }
    let target = tunnel.cname_target();
    let create_dns = if create {
        let records = remote.api.records_at(token, &zone.id, chosen.as_str()).await?;
        if records.iter().any(|r| !r.is_proxied_cname_to(&target)) {
            return Err(DomainError::conflict(
                "app_addresses_name_dns_taken",
                "remove the existing DNS record for this name or choose another name",
            )
            .with("host", chosen));
        }
        records.is_empty()
    } else {
        false
    };
    let wildcard = scope.wildcard();
    let records = remote.api.records_at(token, &zone.id, &wildcard).await?;
    if records.iter().any(|r| !r.is_proxied_cname_to(&target)) {
        return Err(DomainError::conflict(
            "app_addresses_dns_conflict",
            "the existing wildcard DNS record is not a proxied CNAME to this tunnel",
        )
        .with("host", &wildcard));
    }
    let origin = remote.loopback();
    let edit = remote
        .api
        .plan_app_ingress(token, tunnel, create.then_some(chosen), &wildcard, &origin)
        .await?;
    let create = if create {
        Some((
            edit.ok_or_else(|| DomainError::external("cloudflare ingress", "missing planned ingress edit"))?,
            create_dns,
        ))
    } else {
        None
    };
    Ok(ActivationPlan {
        settings: AppAddressSettings {
            scope,
            zone_id: zone.id.clone(),
            tunnel_id: tunnel.tunnel_id().to_owned(),
            origin,
            dns_record_id: None,
            created_ingress: false,
            auto_new_apps: consent.auto_new_apps,
        },
        adoption: adoption.map(|rule| rule.snapshot.clone()),
        create,
        create_wildcard_dns: records.is_empty(),
    })
}

pub(super) fn setup_scope(name: Hostname, zone: Hostname) -> Result<AppAddressScope, DomainError> {
    let host = name.clone();
    AppAddressScope::new(name, zone).map_err(|_| {
        DomainError::invalid(
            "app_addresses_unsupported_domain",
            "choose a supported zone apex or a name one level below the zone",
        )
        .with("host", host)
    })
}

pub(super) fn ingress_taken(host: &Hostname) -> DomainError {
    DomainError::conflict(
        "app_addresses_name_ingress_taken",
        "remove the Cloudflare ingress rule for this name or choose another name",
    )
    .with("host", host)
}

fn check_other_names(
    scope: &AppAddressScope,
    rules: &[IngressRule],
    publications: &[Publication],
    http_port: u16,
    ips: &[IpAddr],
) -> Result<(), DomainError> {
    let names = unpublished_origin_names(scope, rules, publications, http_port, ips);
    if names.is_empty() {
        return Ok(());
    }
    Err(DomainError::conflict(
        "app_addresses_unpublished_ingress",
        "publish the other LarOS names in this zone before enabling app addresses",
    )
    .with("hosts", names.into_iter().collect::<Vec<_>>().join(", ")))
}

pub(super) fn adoption_candidate<'a>(
    rules: &'a [IngressRule],
    chosen: &Hostname,
    http_port: u16,
    ips: &[IpAddr],
) -> Result<&'a IngressRule, DomainError> {
    let mut matches = rules.iter().filter(|rule| names_host(rule, chosen));
    let first = matches.next().ok_or_else(unknown_name)?;
    if matches.next().is_some() {
        return Err(DomainError::conflict(
            "app_addresses_ambiguous_ingress",
            "leave only one ingress rule for this LarOS name before adopting it",
        )
        .with("host", chosen));
    }
    if !is_laros_origin(&first.service, http_port, ips) {
        return Err(unknown_name());
    }
    Ok(first)
}

fn unknown_name() -> DomainError {
    DomainError::invalid(
        "app_addresses_name_not_published",
        "choose a published LarOS name or an ingress rule that reaches LarOS",
    )
}

pub(super) fn use_chosen_name(host: &Hostname, chosen: &Hostname) -> DomainError {
    DomainError::conflict(
        "app_addresses_use_chosen_name",
        "open the chosen LarOS name before enabling app addresses",
    )
    .with("host", host)
    .with("chosen", chosen)
}
