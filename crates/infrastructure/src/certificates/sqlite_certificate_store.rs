use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime};

use async_trait::async_trait;
use lar_domain::DomainError;
use lar_domain::certificates::{
    AcmeEnvironment, Certificate, CertificateId, CertificateSource, CertificateStatus, CertificateStore,
    KeyMaterial, LocalCa,
};
use sha2::{Digest, Sha256};
use sqlx::SqlitePool;
use tokio::io::AsyncWriteExt;

/// Metadata in `certificates_items`, the key and chain of each certificate in
/// one `dir/<id>/material.json` and the local authority under `dir/ca/`.
/// Files are created `0600`.
#[derive(Debug, Clone)]
pub struct SqliteCertificateStore {
    pool: SqlitePool,
    dir: PathBuf,
}

impl SqliteCertificateStore {
    /// `dir` is usually `<LAR_DATA_DIR>/certificates`; it is created if missing.
    pub fn open(pool: SqlitePool, dir: impl Into<PathBuf>) -> Result<Self, DomainError> {
        let dir = dir.into();
        std::fs::create_dir_all(&dir).map_err(io("create certificates folder"))?;
        std::fs::set_permissions(&dir, std::fs::Permissions::from_mode(0o700))
            .map_err(io("protect certificates folder"))?;
        Ok(Self { pool, dir })
    }

    /// Folder of one certificate. Ids are chosen by LarOS, but stay inside `dir` regardless.
    fn folder(&self, id: &CertificateId) -> Result<PathBuf, DomainError> {
        let ok = !id.as_str().is_empty()
            && id.as_str() != "ca"
            && !id.as_str().starts_with('.')
            && id
                .as_str()
                .bytes()
                .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-' || b == b'.');
        if !ok {
            return Err(DomainError::Invalid(format!("bad certificate id {id}")));
        }
        Ok(self.dir.join(id.as_str()))
    }
}

fn io(what: &'static str) -> impl Fn(std::io::Error) -> DomainError {
    move |e| DomainError::external(what, e)
}

fn db(e: sqlx::Error) -> DomainError {
    DomainError::external("database", e)
}

/// Writes through a temporary file and renames, so a crash never leaves half a key.
pub(super) async fn write_private(path: &Path, contents: &[u8]) -> Result<(), DomainError> {
    let tmp = path.with_extension("tmp");
    let mut file = tokio::fs::OpenOptions::new()
        .write(true)
        .create(true)
        .truncate(true)
        .mode(0o600)
        .open(&tmp)
        .await
        .map_err(io("write certificate file"))?;
    file.write_all(contents)
        .await
        .map_err(io("write certificate file"))?;
    file.sync_all().await.map_err(io("write certificate file"))?;
    tokio::fs::rename(&tmp, path)
        .await
        .map_err(io("write certificate file"))
}

async fn read_optional(path: &Path) -> Result<Option<Vec<u8>>, DomainError> {
    match tokio::fs::read(path).await {
        Ok(bytes) => Ok(Some(bytes)),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(None),
        Err(e) => Err(io("read certificate file")(e)),
    }
}

async fn remove_dir(path: &Path) -> Result<(), DomainError> {
    match tokio::fs::remove_dir_all(path).await {
        Err(e) if e.kind() != std::io::ErrorKind::NotFound => Err(io("remove certificate files")(e)),
        _ => Ok(()),
    }
}

/// One file holding a certificate's key and chain.
const MATERIAL: &str = "material.json";
/// The layout before `material.json`: two files written one after the other.
const LEGACY_KEY: &str = "key.pem";
const LEGACY_CHAIN: &str = "cert.pem";

#[derive(serde::Serialize, serde::Deserialize)]
struct StoredPair {
    key_pem: String,
    chain_pem: String,
}

/// The key and chain in `folder`, from `material.json` or the older two files.
async fn read_material(folder: &Path) -> Result<Option<KeyMaterial>, DomainError> {
    if let Some(json) = read_optional(&folder.join(MATERIAL)).await? {
        let pair: StoredPair =
            serde_json::from_slice(&json).map_err(|e| DomainError::external("certificate file", e))?;
        return Ok(Some(KeyMaterial {
            chain_pem: pair.chain_pem,
            key_pem: pair.key_pem,
        }));
    }
    let (Some(chain), Some(key)) = (
        read_optional(&folder.join(LEGACY_CHAIN)).await?,
        read_optional(&folder.join(LEGACY_KEY)).await?,
    ) else {
        return Ok(None);
    };
    Ok(Some(KeyMaterial {
        chain_pem: text(chain)?,
        key_pem: text(key)?,
    }))
}

fn text(bytes: Vec<u8>) -> Result<String, DomainError> {
    String::from_utf8(bytes).map_err(|e| DomainError::external("certificate file", e))
}

#[derive(sqlx::FromRow)]
struct Row {
    id: String,
    source: String,
    names: String,
    not_after: i64,
    status: String,
    last_error: Option<String>,
    acme_environment: Option<String>,
}

impl Row {
    fn into_certificate(self) -> Result<Certificate, DomainError> {
        let bad = |what: &str| DomainError::external("stored certificate", format!("bad {what}"));
        Ok(Certificate {
            id: CertificateId::from_stored(self.id),
            source: match self.source.as_str() {
                "local" => CertificateSource::Local,
                "acme" => CertificateSource::Acme,
                "tailscale" => CertificateSource::Tailscale,
                _ => return Err(bad("source")),
            },
            names: serde_json::from_str(&self.names).map_err(|_| bad("names"))?,
            not_after: SystemTime::UNIX_EPOCH
                + Duration::from_secs(u64::try_from(self.not_after).map_err(|_| bad("date"))?),
            status: match self.status.as_str() {
                "active" => CertificateStatus::Active,
                "pending" => CertificateStatus::Pending,
                "failed" => CertificateStatus::Failed,
                _ => return Err(bad("status")),
            },
            last_error: self.last_error,
            acme_environment: match self.acme_environment.as_deref() {
                None => None,
                Some("production") => Some(AcmeEnvironment::Production),
                Some("staging") => Some(AcmeEnvironment::Staging),
                Some(_) => return Err(bad("environment")),
            },
        })
    }
}

fn source_str(s: CertificateSource) -> &'static str {
    match s {
        CertificateSource::Local => "local",
        CertificateSource::Acme => "acme",
        CertificateSource::Tailscale => "tailscale",
    }
}

fn environment_str(e: AcmeEnvironment) -> &'static str {
    match e {
        AcmeEnvironment::Production => "production",
        AcmeEnvironment::Staging => "staging",
    }
}

fn status_str(s: CertificateStatus) -> &'static str {
    match s {
        CertificateStatus::Active => "active",
        CertificateStatus::Pending => "pending",
        CertificateStatus::Failed => "failed",
    }
}

/// Inserts or replaces the metadata row of `cert`.
async fn upsert(pool: &SqlitePool, cert: &Certificate) -> Result<(), DomainError> {
    let not_after = cert
        .not_after
        .duration_since(SystemTime::UNIX_EPOCH)
        .map_err(|e| DomainError::external("certificate date", e))?
        .as_secs();
    let names =
        serde_json::to_string(&cert.names).map_err(|e| DomainError::external("certificate names", e))?;
    sqlx::query(
        "INSERT INTO certificates_items
                (id, source, names, not_after, status, last_error, acme_environment)
             VALUES (?, ?, ?, ?, ?, ?, ?)
             ON CONFLICT (id) DO UPDATE SET source = excluded.source, names = excluded.names,
                not_after = excluded.not_after, status = excluded.status,
                last_error = excluded.last_error, acme_environment = excluded.acme_environment",
    )
    .bind(cert.id.as_str())
    .bind(source_str(cert.source))
    .bind(names)
    .bind(i64::try_from(not_after).map_err(|e| DomainError::external("certificate date", e))?)
    .bind(status_str(cert.status))
    .bind(&cert.last_error)
    .bind(cert.acme_environment.map(environment_str))
    .execute(pool)
    .await
    .map_err(db)?;
    Ok(())
}

const SELECT: &str =
    "SELECT id, source, names, not_after, status, last_error, acme_environment FROM certificates_items";

#[async_trait]
impl CertificateStore for SqliteCertificateStore {
    async fn load_ca(&self) -> Result<Option<LocalCa>, DomainError> {
        let ca = self.dir.join("ca");
        let (Some(cert_pem), Some(key_pem), Some(der)) = (
            read_optional(&ca.join("cert.pem")).await?,
            read_optional(&ca.join("key.pem")).await?,
            read_optional(&ca.join("cert.der")).await?,
        ) else {
            return Ok(None);
        };
        Ok(Some(LocalCa {
            cert_pem: text(cert_pem)?,
            key_pem: text(key_pem)?,
            fingerprint: Sha256::digest(&der).into(),
            cert_der: der,
        }))
    }

    async fn save_ca(&self, ca: &LocalCa) -> Result<(), DomainError> {
        let dir = self.dir.join("ca");
        tokio::fs::create_dir_all(&dir)
            .await
            .map_err(io("create certificate folder"))?;
        write_private(&dir.join("key.pem"), ca.key_pem.as_bytes()).await?;
        write_private(&dir.join("cert.pem"), ca.cert_pem.as_bytes()).await?;
        // Written last: its presence means the other two are complete.
        write_private(&dir.join("cert.der"), &ca.cert_der).await
    }

    async fn delete_ca(&self) -> Result<(), DomainError> {
        remove_dir(&self.dir.join("ca")).await
    }

    async fn list(&self) -> Result<Vec<Certificate>, DomainError> {
        sqlx::query_as::<_, Row>(SELECT)
            .fetch_all(&self.pool)
            .await
            .map_err(db)?
            .into_iter()
            .map(Row::into_certificate)
            .collect()
    }

    async fn load(&self, id: &CertificateId) -> Result<Option<(Certificate, KeyMaterial)>, DomainError> {
        let folder = self.folder(id)?;
        let row = sqlx::query_as::<_, Row>(sqlx::AssertSqlSafe(format!("{SELECT} WHERE id = ?")))
            .bind(id.as_str())
            .fetch_optional(&self.pool)
            .await
            .map_err(db)?;
        let Some(row) = row else { return Ok(None) };
        let Some(material) = read_material(&folder).await? else {
            return Ok(None);
        };
        Ok(Some((row.into_certificate()?, material)))
    }

    async fn save(&self, cert: &Certificate, material: &KeyMaterial) -> Result<(), DomainError> {
        let folder = self.folder(&cert.id)?;
        tokio::fs::create_dir_all(&folder)
            .await
            .map_err(io("create certificate folder"))?;
        // Key and chain in one file, replaced by a single rename: a crash can
        // never leave a new key next to the old certificate.
        let pair = StoredPair {
            key_pem: material.key_pem.clone(),
            chain_pem: material.chain_pem.clone(),
        };
        let json = serde_json::to_vec(&pair).map_err(|e| DomainError::external("certificate file", e))?;
        write_private(&folder.join(MATERIAL), &json).await?;
        for legacy in [LEGACY_KEY, LEGACY_CHAIN] {
            let _ = tokio::fs::remove_file(folder.join(legacy)).await;
        }
        upsert(&self.pool, cert).await
    }

    async fn record(&self, cert: &Certificate) -> Result<(), DomainError> {
        self.folder(&cert.id)?;
        upsert(&self.pool, cert).await
    }

    async fn delete(&self, id: &CertificateId) -> Result<(), DomainError> {
        let folder = self.folder(id)?;
        sqlx::query("DELETE FROM certificates_items WHERE id = ?")
            .bind(id.as_str())
            .execute(&self.pool)
            .await
            .map_err(db)?;
        remove_dir(&folder).await
    }
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]

    use super::*;
    use crate::db;

    async fn store() -> (SqliteCertificateStore, tempfile::TempDir) {
        let tmp = tempfile::tempdir().unwrap();
        let store =
            SqliteCertificateStore::open(db::memory().await.unwrap(), tmp.path().join("certs")).unwrap();
        (store, tmp)
    }

    fn cert(id: &str) -> Certificate {
        Certificate {
            id: CertificateId::from_stored(id),
            source: CertificateSource::Local,
            names: vec!["lar".into(), "192.168.0.2".into()],
            not_after: SystemTime::UNIX_EPOCH + Duration::from_secs(1_900_000_000),
            status: CertificateStatus::Active,
            last_error: None,
            acme_environment: None,
        }
    }

    fn material() -> KeyMaterial {
        KeyMaterial {
            chain_pem: "chain".into(),
            key_pem: "key".into(),
        }
    }

    #[tokio::test]
    async fn saves_loads_and_replaces_certificates() {
        let (store, tmp) = store().await;
        store.save(&cert("local"), &material()).await.unwrap();
        let mut newer = cert("local");
        newer.names = vec!["lar".into()];
        newer.acme_environment = Some(AcmeEnvironment::Staging);
        store.save(&newer, &material()).await.unwrap();
        assert_eq!(store.list().await.unwrap(), [newer.clone()]);
        let (loaded, m) = store.load(&CertificateId::local()).await.unwrap().unwrap();
        assert_eq!((loaded, m), (newer, material()));
        let key = tmp.path().join("certs/local/material.json");
        assert_eq!(
            std::fs::metadata(key).unwrap().permissions().mode() & 0o777,
            0o600
        );

        store.delete(&CertificateId::local()).await.unwrap();
        assert!(store.load(&CertificateId::local()).await.unwrap().is_none());
        store.delete(&CertificateId::local()).await.unwrap();
    }

    #[tokio::test]
    async fn authority_round_trip() {
        let (store, _tmp) = store().await;
        assert!(store.load_ca().await.unwrap().is_none());
        let ca = LocalCa {
            cert_pem: "pem".into(),
            key_pem: "key".into(),
            cert_der: vec![1, 2, 3],
            fingerprint: Sha256::digest([1, 2, 3]).into(),
        };
        store.save_ca(&ca).await.unwrap();
        assert_eq!(store.load_ca().await.unwrap(), Some(ca));
        store.delete_ca().await.unwrap();
        assert!(store.load_ca().await.unwrap().is_none());
    }

    #[tokio::test]
    async fn ids_cannot_leave_the_folder() {
        let (store, _tmp) = store().await;
        for bad in ["../x", "ca", "", ".hidden", "a/b"] {
            assert!(store.save(&cert(bad), &material()).await.is_err(), "{bad}");
        }
    }

    #[tokio::test]
    async fn reads_the_older_two_file_layout_and_replaces_it() {
        let (store, tmp) = store().await;
        store.record(&cert("local")).await.unwrap();
        let folder = tmp.path().join("certs/local");
        std::fs::create_dir_all(&folder).unwrap();
        std::fs::write(folder.join("cert.pem"), "chain").unwrap();
        std::fs::write(folder.join("key.pem"), "key").unwrap();
        let (_, m) = store.load(&CertificateId::local()).await.unwrap().unwrap();
        assert_eq!(m, material());

        store.save(&cert("local"), &material()).await.unwrap();
        assert!(!folder.join("key.pem").exists());
        assert!(!folder.join("cert.pem").exists());
        let (_, m) = store.load(&CertificateId::local()).await.unwrap().unwrap();
        assert_eq!(m, material());
    }
}
