use std::collections::HashMap;
use std::sync::{Arc, PoisonError, RwLock};

use lar_domain::DomainError;
use lar_domain::certificates::{
    Certificate, CertificateId, CertificateSource, KeyMaterial, ServingCertificates,
};
// rustls deprecates the ring provider because it lacks post-quantum key exchange.
// We stay on ring on purpose (ADR 0004): aws-lc-rs carries the OpenSSL license and a
// C/cmake build that cargo zigbuild for the Pi does not need with ring.
#[allow(deprecated)]
use rustls::crypto::ring::default_provider;
use rustls::crypto::ring::sign::any_supported_type;
use rustls::pki_types::pem::PemObject;
use rustls::pki_types::{CertificateDer, PrivateKeyDer};
use rustls::server::{ClientHello, ResolvesServerCert};
use rustls::sign::CertifiedKey;

/// The certificates the HTTPS listener presents, picked per handshake by the
/// requested name (SNI): exact name, then a one-level wildcard, then the local
/// certificate. Installing or removing one affects only the next handshake.
#[derive(Debug, Default)]
pub struct RustlsCertificates {
    entries: RwLock<HashMap<CertificateId, Entry>>,
}

#[derive(Debug)]
struct Entry {
    source: CertificateSource,
    names: Vec<String>,
    key: Arc<CertifiedKey>,
}

impl RustlsCertificates {
    /// TLS settings for the HTTPS listener: TLS 1.2 and 1.3 with the `ring`
    /// provider and certificates from `self`.
    // shortcut: ALPN offers only HTTP/1.1; add h2 once the server speaks HTTP/2.
    #[allow(deprecated)]
    pub fn server_config(self: Arc<Self>) -> Result<Arc<rustls::ServerConfig>, DomainError> {
        let mut config = rustls::ServerConfig::builder_with_provider(Arc::new(default_provider()))
            .with_safe_default_protocol_versions()
            .map_err(|e| DomainError::external("tls settings", e))?
            .with_no_client_auth()
            .with_cert_resolver(self);
        config.alpn_protocols = vec![b"http/1.1".to_vec()];
        Ok(Arc::new(config))
    }

    fn pick(&self, server_name: Option<&str>) -> Option<Arc<CertifiedKey>> {
        let entries = self.entries.read().unwrap_or_else(PoisonError::into_inner);
        let local = || {
            entries
                .values()
                .find(|e| e.source == CertificateSource::Local)
                .map(|e| e.key.clone())
        };
        let Some(name) = server_name.map(str::to_ascii_lowercase) else {
            return local();
        };
        let wildcard = name.split_once('.').map(|(_, parent)| format!("*.{parent}"));
        let covers = |n: &String| *n == name;
        entries
            .values()
            .find(|e| e.names.iter().any(covers))
            .or_else(|| {
                let wildcard = wildcard.as_ref()?;
                entries.values().find(|e| e.names.iter().any(|n| n == wildcard))
            })
            .map(|e| e.key.clone())
            .or_else(local)
    }
}

impl ResolvesServerCert for RustlsCertificates {
    fn resolve(&self, hello: ClientHello<'_>) -> Option<Arc<CertifiedKey>> {
        self.pick(hello.server_name())
    }
}

fn invalid(what: &str) -> impl Fn(rustls::pki_types::pem::Error) -> DomainError + '_ {
    move |e| DomainError::Invalid(format!("{what} is not valid PEM: {e}"))
}

impl ServingCertificates for RustlsCertificates {
    fn install(&self, cert: &Certificate, material: &KeyMaterial) -> Result<(), DomainError> {
        let chain = CertificateDer::pem_slice_iter(material.chain_pem.as_bytes())
            .collect::<Result<Vec<_>, _>>()
            .map_err(invalid("certificate chain"))?;
        if chain.is_empty() {
            return Err(DomainError::Invalid("certificate chain is empty".into()));
        }
        let key =
            PrivateKeyDer::from_pem_slice(material.key_pem.as_bytes()).map_err(invalid("private key"))?;
        let signer =
            any_supported_type(&key).map_err(|e| DomainError::Invalid(format!("unsupported key: {e}")))?;
        let entry = Entry {
            source: cert.source,
            names: cert.names.iter().map(|n| n.to_ascii_lowercase()).collect(),
            key: Arc::new(CertifiedKey::new(chain, signer)),
        };
        self.entries
            .write()
            .unwrap_or_else(PoisonError::into_inner)
            .insert(cert.id.clone(), entry);
        Ok(())
    }

    fn remove(&self, id: &CertificateId) {
        self.entries
            .write()
            .unwrap_or_else(PoisonError::into_inner)
            .remove(id);
    }
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]

    use std::time::{Duration, SystemTime};

    use lar_domain::certificates::{CertificateAuthority, CertificateStatus, ServerCertRequest};

    use super::*;
    use crate::certificates::RcgenAuthority;

    fn issued(id: &str, source: CertificateSource, names: &[&str]) -> (Certificate, KeyMaterial) {
        let now = SystemTime::now();
        let ca = RcgenAuthority.create("lar", now).unwrap();
        let request = ServerCertRequest {
            dns_names: names.iter().map(|n| (*n).to_owned()).collect(),
            ips: vec![],
            not_before: now,
            not_after: now + Duration::from_secs(3600),
        };
        let material = RcgenAuthority.issue(&ca, &request).unwrap();
        let cert = Certificate {
            id: CertificateId::from_stored(id),
            source,
            names: request.dns_names,
            not_after: request.not_after,
            status: CertificateStatus::Active,
            last_error: None,
            acme_environment: None,
        };
        (cert, material)
    }

    fn same(a: &Option<Arc<CertifiedKey>>, b: &Option<Arc<CertifiedKey>>) -> bool {
        match (a, b) {
            (Some(a), Some(b)) => Arc::ptr_eq(a, b),
            (None, None) => true,
            _ => false,
        }
    }

    #[test]
    fn picks_exact_then_wildcard_then_local() {
        let certs = RustlsCertificates::default();
        assert!(
            certs.pick(Some("lar.local")).is_none(),
            "nothing installed, handshake refused"
        );

        let (local, m) = issued("local", CertificateSource::Local, &["lar.local"]);
        certs.install(&local, &m).unwrap();
        let (wild, m) = issued(
            "acme-home",
            CertificateSource::Acme,
            &["home.example.local", "*.home.example.local"],
        );
        certs.install(&wild, &m).unwrap();

        let local_key = certs.pick(None);
        assert!(local_key.is_some());
        assert!(same(&certs.pick(Some("LAR.local")), &local_key));
        let wild_key = certs.pick(Some("home.example.local"));
        assert!(!same(&wild_key, &local_key));
        assert!(same(&certs.pick(Some("tv.home.example.local")), &wild_key));
        assert!(
            same(&certs.pick(Some("a.tv.home.example.local")), &local_key),
            "wildcards cover one level"
        );

        certs.remove(&CertificateId::local());
        assert!(certs.pick(Some("other.example")).is_none());
    }

    #[test]
    fn rejects_garbage() {
        let certs = RustlsCertificates::default();
        let (cert, _) = issued("local", CertificateSource::Local, &["lar"]);
        let bad = KeyMaterial {
            chain_pem: "nope".into(),
            key_pem: "nope".into(),
        };
        assert!(matches!(certs.install(&cert, &bad), Err(DomainError::Invalid(_))));
    }

    #[test]
    fn builds_a_server_config() {
        assert!(Arc::new(RustlsCertificates::default()).server_config().is_ok());
    }

    /// A real handshake: a client that trusts only the local authority accepts the
    /// server certificate by name and by IP, so the name constraints hold up in webpki.
    #[tokio::test]
    async fn clients_trusting_the_authority_accept_the_certificate() {
        use lar_domain::certificates::LocalNames;
        use rustls::pki_types::ServerName;

        let now = SystemTime::now();
        let ca = RcgenAuthority.create("lar", now).unwrap();
        let names = LocalNames::new("lar", vec!["192.168.0.2".parse().unwrap()]);
        let request = ServerCertRequest {
            dns_names: names.dns.clone(),
            ips: names.ips.clone(),
            not_before: now - Duration::from_secs(60),
            not_after: now + Duration::from_secs(3600),
        };
        let material = RcgenAuthority.issue(&ca, &request).unwrap();
        let cert = Certificate {
            id: CertificateId::local(),
            source: CertificateSource::Local,
            names: names.all(),
            not_after: request.not_after,
            status: CertificateStatus::Active,
            last_error: None,
            acme_environment: None,
        };
        let serving = Arc::new(RustlsCertificates::default());
        serving.install(&cert, &material).unwrap();
        let server_config = serving.server_config().unwrap();

        let mut roots = rustls::RootCertStore::empty();
        roots.add(CertificateDer::from(ca.cert_der.clone())).unwrap();
        #[allow(deprecated)]
        let provider = Arc::new(default_provider());
        let client_config = Arc::new(
            rustls::ClientConfig::builder_with_provider(provider)
                .with_safe_default_protocol_versions()
                .unwrap()
                .with_root_certificates(roots)
                .with_no_client_auth(),
        );

        for name in ["lar.local", "localhost", "192.168.0.2"] {
            let (client_io, server_io) = tokio::io::duplex(16 * 1024);
            let acceptor = tokio_rustls::TlsAcceptor::from(server_config.clone());
            let server = tokio::spawn(async move { acceptor.accept(server_io).await.map(|_| ()) });
            let connector = tokio_rustls::TlsConnector::from(client_config.clone());
            let server_name = ServerName::try_from(name.to_owned()).unwrap();
            let result = connector.connect(server_name, client_io).await;
            assert!(result.is_ok(), "{name}: {:?}", result.err());
            server.await.unwrap().unwrap();
        }
    }
}
