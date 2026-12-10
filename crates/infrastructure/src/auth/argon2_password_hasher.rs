use argon2::{Argon2, PasswordHasher as _, PasswordVerifier as _, password_hash};
use async_trait::async_trait;
use lar_domain::DomainError;
use lar_domain::auth::{Password, PasswordHasher};

/// Argon2id with the library's default parameters, run off the async threads.
/// Also checks scrypt PHC strings (`$scrypt$...`), the format accounts imported
/// from Home io arrive in (see `docs/features/migration.md`).
#[derive(Debug, Default, Clone, Copy)]
pub struct Argon2PasswordHasher;

#[async_trait]
impl PasswordHasher for Argon2PasswordHasher {
    async fn hash(&self, password: &Password) -> Result<String, DomainError> {
        let password = password.as_str().to_owned();
        blocking(move || {
            Argon2::default()
                .hash_password(password.as_bytes())
                .map(|h| h.to_string())
                .map_err(|e| DomainError::external("password hashing", e))
        })
        .await
    }

    async fn verify(&self, password: &str, hash: Option<&str>) -> Result<bool, DomainError> {
        let password = password.to_owned();
        let hash = hash.map(str::to_owned);
        blocking(move || {
            let argon2 = Argon2::default();
            let Some(hash) = hash else {
                // No such user: do the same amount of work, then fail.
                let _ = argon2.hash_password(password.as_bytes());
                return Ok(false);
            };
            if hash.starts_with("$scrypt$") {
                return verify_scrypt(password.as_bytes(), &hash);
            }
            match argon2.verify_password(password.as_bytes(), hash.as_str()) {
                Ok(()) => Ok(true),
                Err(password_hash::Error::PasswordInvalid) => Ok(false),
                Err(e) => Err(DomainError::external("password check", e)),
            }
        })
        .await
    }
}

fn verify_scrypt(password: &[u8], hash: &str) -> Result<bool, DomainError> {
    use scrypt::password_hash::PasswordVerifier as _;
    let hash =
        scrypt::phc::PasswordHash::new(hash).map_err(|e| DomainError::external("password check", e))?;
    match scrypt::Scrypt::new().verify_password(password, &hash) {
        Ok(()) => Ok(true),
        Err(password_hash::Error::PasswordInvalid) => Ok(false),
        Err(e) => Err(DomainError::external("password check", e)),
    }
}

async fn blocking<T: Send + 'static>(
    work: impl FnOnce() -> Result<T, DomainError> + Send + 'static,
) -> Result<T, DomainError> {
    tokio::task::spawn_blocking(work)
        .await
        .map_err(|e| DomainError::external("password hashing", e))?
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn hash_then_verify() {
        let hasher = Argon2PasswordHasher;
        let hash = hasher
            .hash(&Password::parse("secret-pass").unwrap())
            .await
            .unwrap();
        assert!(hash.starts_with("$argon2id$"));
        assert!(!hash.contains("secret-pass"));
        assert!(hasher.verify("secret-pass", Some(&hash)).await.unwrap());
        assert!(!hasher.verify("other-pass", Some(&hash)).await.unwrap());
        assert!(!hasher.verify("secret-pass", None).await.unwrap());
    }

    #[tokio::test]
    async fn verifies_imported_scrypt_hashes() {
        // A known vector (passlib docs) for the password "password".
        let hash = "$scrypt$ln=16,r=8,p=1$aM15713r3Xsvxbi31lqr1Q$nFNh2CVHVjNldFVKDHDlm4CbdRSCdEBsjjJxD+iCs5E";
        let hasher = Argon2PasswordHasher;
        assert!(hasher.verify("password", Some(hash)).await.unwrap());
        assert!(!hasher.verify("wrong", Some(hash)).await.unwrap());
    }
}
