use std::net::IpAddr;
use std::time::{Duration, SystemTime};

use lar_domain::DomainError;
use lar_domain::certificates::{CertificateAuthority, KeyMaterial, LocalCa, ServerCertRequest};
use rcgen::{
    BasicConstraints, CertificateParams, CidrSubnet, DistinguishedName, DnType, ExtendedKeyUsagePurpose,
    GeneralSubtree, IsCa, Issuer, KeyPair, KeyUsagePurpose, NameConstraints, PKCS_ECDSA_P256_SHA256, SanType,
};
use sha2::{Digest, Sha256};
use time::OffsetDateTime;

/// How long the local authority itself lasts.
const CA_VALIDITY: Duration = Duration::from_secs(10 * 365 * 24 * 3600);

/// Ranges the local authority may sign: loopback, private, Tailscale CGNAT, IPv6 ULA and loopback.
const PERMITTED_RANGES: [(&str, u8); 7] = [
    ("127.0.0.0", 8),
    ("10.0.0.0", 8),
    ("172.16.0.0", 12),
    ("192.168.0.0", 16),
    ("100.64.0.0", 10),
    ("fc00::", 7),
    ("::1", 128),
];

/// Keys and certificates with `rcgen` (ECDSA P-256, `ring` backend).
#[derive(Debug, Default, Clone, Copy)]
pub struct RcgenAuthority;

fn failed(e: impl std::fmt::Display) -> DomainError {
    DomainError::external("certificate signing", e)
}

fn to_time(t: SystemTime) -> Result<OffsetDateTime, DomainError> {
    let secs = t
        .duration_since(SystemTime::UNIX_EPOCH)
        .map_err(failed)?
        .as_secs();
    OffsetDateTime::from_unix_timestamp(i64::try_from(secs).map_err(failed)?).map_err(failed)
}

impl CertificateAuthority for RcgenAuthority {
    /// `hostname` only names the authority; its constraints never include it.
    fn create(&self, hostname: &str, now: SystemTime) -> Result<LocalCa, DomainError> {
        let key = KeyPair::generate_for(&PKCS_ECDSA_P256_SHA256).map_err(failed)?;
        let mut params = CertificateParams::default();
        let mut dn = DistinguishedName::new();
        dn.push(DnType::CommonName, format!("LarOS {hostname} (local)"));
        dn.push(DnType::OrganizationName, "LarOS");
        params.distinguished_name = dn;
        params.is_ca = IsCa::Ca(BasicConstraints::Constrained(0));
        params.key_usages = vec![KeyUsagePurpose::KeyCertSign, KeyUsagePurpose::CrlSign];
        params.not_before = to_time(now)?;
        params.not_after = to_time(now + CA_VALIDITY)?;
        // A leaked key still cannot vouch for anyone else's site: only reserved
        // local namespaces. A bare host name is left out on purpose, since a
        // constraint also allows its subdomains (`app` would allow `*.app`).
        let mut permitted: Vec<GeneralSubtree> = ["local", "home.arpa", "localhost"]
            .into_iter()
            .map(|d| GeneralSubtree::DnsName(d.to_owned()))
            .collect();
        for (addr, prefix) in PERMITTED_RANGES {
            let ip: IpAddr = addr.parse().map_err(failed)?;
            permitted.push(GeneralSubtree::IpAddress(CidrSubnet::from_addr_prefix(
                ip, prefix,
            )));
        }
        params.name_constraints = Some(NameConstraints {
            permitted_subtrees: permitted,
            excluded_subtrees: vec![],
        });
        let cert = params.self_signed(&key).map_err(failed)?;
        let der = cert.der().to_vec();
        Ok(LocalCa {
            cert_pem: cert.pem(),
            key_pem: key.serialize_pem(),
            fingerprint: Sha256::digest(&der).into(),
            cert_der: der,
        })
    }

    fn issue(&self, ca: &LocalCa, request: &ServerCertRequest) -> Result<KeyMaterial, DomainError> {
        let ca_key = KeyPair::from_pem(&ca.key_pem).map_err(failed)?;
        let issuer = Issuer::from_ca_cert_pem(&ca.cert_pem, ca_key).map_err(failed)?;
        let key = KeyPair::generate_for(&PKCS_ECDSA_P256_SHA256).map_err(failed)?;
        let mut params = CertificateParams::default();
        let mut dn = DistinguishedName::new();
        dn.push(
            DnType::CommonName,
            request.dns_names.first().cloned().unwrap_or_else(|| "lar".into()),
        );
        params.distinguished_name = dn;
        params.subject_alt_names = request
            .dns_names
            .iter()
            .map(|d| Ok(SanType::DnsName(d.clone().try_into().map_err(failed)?)))
            .chain(request.ips.iter().map(|ip| Ok(SanType::IpAddress(*ip))))
            .collect::<Result<_, DomainError>>()?;
        params.key_usages = vec![KeyUsagePurpose::DigitalSignature];
        params.extended_key_usages = vec![ExtendedKeyUsagePurpose::ServerAuth];
        params.not_before = to_time(request.not_before)?;
        params.not_after = to_time(request.not_after)?;
        params.use_authority_key_identifier_extension = true;
        let cert = params.signed_by(&key, &issuer).map_err(failed)?;
        // Chain: the server certificate, then the authority that signed it.
        Ok(KeyMaterial {
            chain_pem: format!("{}{}", cert.pem(), ca.cert_pem),
            key_pem: key.serialize_pem(),
        })
    }
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]

    use super::*;

    #[test]
    fn creates_an_authority_and_signs_a_server_certificate() {
        let now = SystemTime::now();
        let ca = RcgenAuthority.create("lar", now).unwrap();
        assert!(ca.cert_pem.starts_with("-----BEGIN CERTIFICATE-----"));
        assert_eq!(ca.fingerprint, <[u8; 32]>::from(Sha256::digest(&ca.cert_der)));

        let request = ServerCertRequest {
            dns_names: vec!["lar.local".into(), "localhost".into()],
            ips: vec!["192.168.0.2".parse().unwrap()],
            not_before: now,
            not_after: now + Duration::from_secs(86_400),
        };
        let material = RcgenAuthority.issue(&ca, &request).unwrap();
        assert_eq!(material.chain_pem.matches("BEGIN CERTIFICATE").count(), 2);
        assert!(material.key_pem.contains("PRIVATE KEY"));
    }
}
