//! The certificates feature: LarOS's own authority and Let's Encrypt.

use std::path::Path;
use std::sync::Arc;

use lar_api::certificates::CertificatesState;
use lar_application::certificates::{
    ActivateStoredCertificates, AnswerHttpChallenge, ConfigureAcme, DisableLocalHttps, EnableLocalHttps,
    GetAcmeSettings, GetLocalCa, Http01Tokens, IssueAcmeCertificate, ListCertificates, LocalIssuer,
    RenewAcmeCertificate, RenewLocalCertificate, SetCloudflareToken,
};
use lar_application::cloudflare::CredentialService;
use lar_infrastructure::SqlitePool;
use lar_infrastructure::auth::SystemClock;
use lar_infrastructure::certificates::{
    CloudflareDns, InstantAcmeClient, RcgenAuthority, RustlsCertificates, SqliteAcmeSettings,
    SqliteCertificateStore, SystemNetworkIdentity,
};

/// The state, the renewals that `main` repeats and the store Tailscale's certificate also uses.
pub struct Certificates {
    pub state: CertificatesState,
    pub renew_local: RenewLocalCertificate,
    pub renew_acme: RenewAcmeCertificate,
    pub store: Arc<SqliteCertificateStore>,
}

/// Loads the stored certificates into `serving`, what the HTTPS listeners answer with.
pub async fn build(
    data_dir: &Path,
    db: SqlitePool,
    serving: Arc<RustlsCertificates>,
    cloudflare_credential: Arc<CredentialService>,
) -> anyhow::Result<Certificates> {
    let cert_dir = data_dir.join("certificates");
    let cert_store = Arc::new(SqliteCertificateStore::open(db.clone(), cert_dir.clone())?);
    let acme_settings = Arc::new(SqliteAcmeSettings::new(db));
    let cloudflare = Arc::new(CloudflareDns::new()?);
    let http01 = Http01Tokens::default();
    let identity = Arc::new(SystemNetworkIdentity);
    let local_issuer = LocalIssuer::new(
        Arc::new(RcgenAuthority),
        cert_store.clone(),
        serving.clone(),
        identity.clone(),
        Arc::new(SystemClock),
    );
    for (id, e) in ActivateStoredCertificates::new(cert_store.clone(), serving.clone())
        .execute()
        .await?
    {
        tracing::warn!(%id, error = %e, "stored certificate not served");
    }
    let issue_acme = IssueAcmeCertificate::new(
        Arc::new(InstantAcmeClient::new(cert_dir)),
        acme_settings.clone(),
        cert_store.clone(),
        serving.clone(),
        cloudflare.clone(),
        http01.clone(),
        cloudflare_credential.clone(),
    );
    let renew_acme = RenewAcmeCertificate::new(
        issue_acme.clone(),
        acme_settings.clone(),
        cert_store.clone(),
        Arc::new(SystemClock),
    );
    let state = CertificatesState {
        list: ListCertificates::new(cert_store.clone()),
        enable_local: EnableLocalHttps::new(local_issuer.clone()),
        disable_local: DisableLocalHttps::new(local_issuer.clone()),
        local_ca: GetLocalCa::new(cert_store.clone(), identity),
        acme_settings: GetAcmeSettings::new(acme_settings.clone(), cloudflare_credential.clone()),
        configure_acme: ConfigureAcme::new(acme_settings, cloudflare_credential.clone()),
        issue_acme,
        set_cloudflare_token: SetCloudflareToken::new(cloudflare, cloudflare_credential),
        answer_challenge: AnswerHttpChallenge::new(http01),
    };
    Ok(Certificates {
        state,
        renew_local: RenewLocalCertificate::new(local_issuer),
        renew_acme,
        store: cert_store,
    })
}
