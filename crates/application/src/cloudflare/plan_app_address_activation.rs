//! Read-only preparation for app-address activation.

use std::net::IpAddr;

use lar_domain::DomainError;
use lar_domain::certificates::ApiToken;
use lar_domain::cloudflare::{
    AppAddressScope, AppAddressSettings, IngressRule, IngressSnapshot, Publication, TunnelToken,
    is_laros_origin, names_host, unpublished_origin_names, zone_for,
};
use lar_domain::gateway::Hostname;

use super::app_address_adoption::AdoptAppAddress;

pub(super) struct ActivationPlan {
    pub settings: AppAddressSettings,
    pub adoption: Option<IngressSnapshot>,
}

pub(super) async fn prepare(
    adopt: &AdoptAppAddress,
    token: &ApiToken,
    tunnel: &TunnelToken,
    chosen: &Hostname,
    request_host: Option<&Hostname>,
    confirm_adoption: bool,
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
    let adoption = if let Some(publication) = publication {
        if publication.route_id.is_some() {
            return Err(unknown_name());
        }
        None
    } else {
        let candidate = adoption_candidate(&rules, chosen, remote.http_port(), &ips)?;
        if !confirm_adoption {
            return Err(DomainError::invalid(
                "app_addresses_adoption_confirmation_required",
                "confirm that the existing Cloudflare ingress rule will be changed",
            )
            .with("host", chosen));
        }
        Some(candidate)
    };
    let zones = remote.api.zones(token).await?;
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
    let scope = AppAddressScope::new(chosen.clone(), Hostname::parse(&zone.name)?)?;
    check_other_names(&scope, &rules, &publications, remote.http_port(), &ips)?;
    if let Some(rule) = adoption {
        adopt.check(token, tunnel, chosen, &zone.id, rule).await?;
    }
    Ok(ActivationPlan {
        settings: AppAddressSettings {
            scope,
            zone_id: zone.id.clone(),
            tunnel_id: tunnel.tunnel_id().to_owned(),
            origin: remote.loopback(),
            dns_record_id: None,
            created_ingress: false,
        },
        adoption: adoption.map(|rule| rule.snapshot.clone()),
    })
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
