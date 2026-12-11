use std::net::IpAddr;

/// What the server saw of the browser behind a session, to tell sessions apart.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct SessionClient {
    /// The `User-Agent` header, cut to [`SessionClient::MAX_AGENT_CHARS`].
    pub user_agent: Option<String>,
    /// The address the request came from.
    pub ip: Option<IpAddr>,
}

impl SessionClient {
    /// Longest user agent kept, in characters.
    pub const MAX_AGENT_CHARS: usize = 256;

    /// Builds one, keeping only a printable, bounded user agent.
    pub fn new(user_agent: Option<&str>, ip: Option<IpAddr>) -> Self {
        let user_agent = user_agent
            .map(|ua| {
                ua.chars()
                    .filter(|c| !c.is_control())
                    .take(Self::MAX_AGENT_CHARS)
                    .collect::<String>()
            })
            .filter(|ua| !ua.trim().is_empty());
        Self { user_agent, ip }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bounds_and_cleans_the_agent() {
        let long = "a".repeat(1000);
        let client = SessionClient::new(Some(&long), None);
        assert_eq!(client.user_agent.unwrap().len(), SessionClient::MAX_AGENT_CHARS);
        assert_eq!(
            SessionClient::new(Some("x\ny"), None).user_agent.as_deref(),
            Some("xy")
        );
        assert_eq!(SessionClient::new(Some("  "), None).user_agent, None);
    }
}
