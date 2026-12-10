use crate::DomainError;

/// Which online storage a cloud drive talks to. Each one is an rclone
/// backend; only Google Drive is offered for now, the enum leaves room for
/// OneDrive or Dropbox later.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum CloudProvider {
    /// Google Drive ("My Drive" of one Google account).
    GoogleDrive,
}

impl CloudProvider {
    /// Name stored in the database and used by the API (`googleDrive`).
    pub fn as_str(self) -> &'static str {
        match self {
            Self::GoogleDrive => "googleDrive",
        }
    }

    /// Reads a stored or requested name.
    pub fn parse(s: &str) -> Result<Self, DomainError> {
        match s {
            "googleDrive" => Ok(Self::GoogleDrive),
            other => Err(DomainError::Invalid(format!("unknown cloud provider {other:?}"))),
        }
    }

    /// The rclone backend (`type = ...` in the config, first argument of
    /// `rclone authorize`).
    pub fn rclone_backend(self) -> &'static str {
        match self {
            Self::GoogleDrive => "drive",
        }
    }

    /// Whether the user must bring their own OAuth client. rclone's shared
    /// Google Drive client is being retired during 2026 (rclone docs), and a
    /// shared client's quota is split among every rclone user anyway.
    pub fn requires_own_client(self) -> bool {
        match self {
            Self::GoogleDrive => true,
        }
    }

    /// Prefix every sign-in page of this provider starts with. The URL rclone
    /// hands out is checked against it before it reaches the user.
    pub fn auth_url_prefix(self) -> &'static str {
        match self {
            Self::GoogleDrive => "https://accounts.google.com/",
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn round_trips_names() {
        let p = CloudProvider::GoogleDrive;
        assert_eq!(CloudProvider::parse(p.as_str()).unwrap(), p);
        assert_eq!(p.rclone_backend(), "drive");
        assert!(CloudProvider::parse("dropbox").is_err());
        assert!(p.requires_own_client());
    }
}
