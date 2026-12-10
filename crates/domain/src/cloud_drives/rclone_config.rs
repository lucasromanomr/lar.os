use super::{CloudProvider, OAuthClient, OAuthToken, RCLONE_REMOTE};

/// The rclone config file of one cloud drive: a single remote named
/// [`RCLONE_REMOTE`] holding the backend, the full-access scope, the token
/// and, when the user brought one, their own OAuth client.
///
/// Every value comes from a validated type: the token is compact JSON (one
/// line), the client id and secret hold only `[A-Za-z0-9._-]`, the rest are
/// constants. The user's folder name never appears here, so nothing typed by
/// the user can add a line or a section.
pub fn render_config(provider: CloudProvider, token: &OAuthToken, client: Option<&OAuthClient>) -> String {
    let mut text = format!(
        "[{RCLONE_REMOTE}]\ntype = {}\nscope = drive\ntoken = {}\n",
        provider.rclone_backend(),
        token.expose()
    );
    if let Some(client) = client {
        text.push_str(&format!(
            "client_id = {}\nclient_secret = {}\n",
            client.id(),
            client.expose_secret()
        ));
    }
    text
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn renders_one_remote() {
        let token = OAuthToken::parse("{\"access_token\":\"a\",\n\"refresh_token\":\"r\\n[evil]\"}").unwrap();
        let text = render_config(CloudProvider::GoogleDrive, &token, None);
        assert_eq!(
            text,
            "[lar]\ntype = drive\nscope = drive\ntoken = {\"access_token\":\"a\",\"refresh_token\":\"r\\n[evil]\"}\n"
        );
        // A newline in a value stays escaped inside the JSON line.
        assert_eq!(text.lines().count(), 4);
    }

    #[test]
    fn adds_the_users_own_client() {
        let token = OAuthToken::parse(r#"{"access_token":"a","refresh_token":"r"}"#).unwrap();
        let client = OAuthClient::parse("id.apps.googleusercontent.com", "GOCSPX-s").unwrap();
        let text = render_config(CloudProvider::GoogleDrive, &token, Some(&client));
        assert!(text.ends_with("client_id = id.apps.googleusercontent.com\nclient_secret = GOCSPX-s\n"));
    }
}
