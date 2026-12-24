use std::fmt;
use std::time::Duration;

/// How long a session lasts after sign-in.
pub const SESSION_TTL: Duration = Duration::from_secs(30 * 24 * 60 * 60);

/// Where a session was opened, which is also the only place it works.
///
/// Browsers do not keep cookies apart by port, so an app opened at home on another port of
/// the server's address can receive the session cookie of the home network. That cookie
/// must be worthless on the public address.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash)]
pub enum SessionReach {
    /// The home network, or a private network such as Tailscale.
    #[default]
    Home,
    /// The public address, through the Cloudflare tunnel.
    Internet,
}

/// The secret a browser holds to prove its session: 32 random bytes, tied to where they
/// were presented. Never printed.
#[derive(Clone, PartialEq, Eq, Hash)]
pub struct SessionToken {
    bytes: [u8; 32],
    reach: SessionReach,
}

impl SessionToken {
    /// A token of the home network; see [`Self::reaching`] for the public address.
    pub fn from_bytes(bytes: [u8; 32]) -> Self {
        Self {
            bytes,
            reach: SessionReach::Home,
        }
    }

    /// The same secret presented at `reach`, which makes it a different session.
    #[must_use]
    pub fn reaching(self, reach: SessionReach) -> Self {
        Self { reach, ..self }
    }

    /// Where this token was presented.
    pub fn reach(&self) -> SessionReach {
        self.reach
    }

    pub fn as_bytes(&self) -> &[u8; 32] {
        &self.bytes
    }
}

impl fmt::Debug for SessionToken {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("SessionToken(***)")
    }
}
