//! [`Authorizer`] with `rclone authorize`, for a server without a browser.
//!
//! rclone starts the OAuth sign-in and waits on `127.0.0.1:53682` for the
//! provider's answer. The Lar asks that local listener for the provider's
//! sign-in page and shows it to the user, on whatever device they use. After
//! signing in, Google sends that browser to `http://127.0.0.1:53682/?code=...`
//! (on the user's device, where nothing answers); the user copies that
//! address into the Lar, which delivers the validated values to rclone on the
//! server. rclone then trades the code for a token with its own OAuth client
//! (or the user's) and prints the token, which the Lar reads.
//!
//! No Lar-run service is involved, and the Lar never holds rclone's client
//! secret: rclone does the exchange.

use std::ffi::OsString;
use std::process::{ExitStatus, Stdio};
use std::sync::Arc;
use std::time::Duration;

use async_trait::async_trait;
use lar_domain::DomainError;
use lar_domain::cloud_drives::{
    AuthCallback, AuthorizationPrompt, Authorizer, CloudProvider, OAuthClient, OAuthToken,
    PendingAuthorization, authorize_link_state, exit_reason, scrub_line,
};
use tokio::io::{AsyncBufReadExt, AsyncReadExt, BufReader, Lines};
use tokio::process::{ChildStderr, ChildStdout, Command};
use tokio::sync::{Mutex as AsyncMutex, OwnedMutexGuard, oneshot};
use tokio_util::sync::{CancellationToken, DropGuard};

use super::rclone_config_dir::RcloneConfigDir;

/// Where `rclone authorize` listens (fixed by rclone).
const LISTENER: &str = "http://127.0.0.1:53682";
/// rclone must print its sign-in link within this long.
const LINK_LIMIT: Duration = Duration::from_secs(20);
/// A sign-in left unfinished is abandoned (and rclone stopped) after this long.
const SIGN_IN_LIMIT: Duration = Duration::from_secs(10 * 60);
/// rclone must trade the code for a token within this long.
const EXCHANGE_LIMIT: Duration = Duration::from_secs(60);
/// How long a new sign-in waits for the previous rclone to let go of the port.
const PORT_WAIT: Duration = Duration::from_secs(10);
/// Most output read from rclone (the token is about 500 bytes).
const MAX_OUTPUT: u64 = 64 * 1024;
const MAX_URL: usize = 4096;

/// What the rclone process left when it ended: its output, the tail of its
/// log, and how it exited.
type Ended = Result<(String, Vec<String>, ExitStatus), String>;

/// Starts sign-ins with `rclone authorize`.
#[derive(Debug)]
pub struct RcloneAuthorizer {
    configs: RcloneConfigDir,
    program: OsString,
    listener: String,
    http: reqwest::Client,
    // One sign-in at a time: rclone's port is fixed. The guard lives in the
    // task that owns the process, until that process is reaped.
    port: Arc<AsyncMutex<()>>,
}

impl RcloneAuthorizer {
    /// Uses `rclone` from the PATH.
    pub fn new(configs: RcloneConfigDir) -> Result<Self, DomainError> {
        Self::with_program(configs, "rclone".into(), LISTENER)
    }

    /// For tests: another program and listener address.
    fn with_program(
        configs: RcloneConfigDir,
        program: OsString,
        listener: &str,
    ) -> Result<Self, DomainError> {
        // reqwest needs the process-wide provider even for plain HTTP.
        crate::certificates::install_crypto_provider();
        let http = reqwest::Client::builder()
            // Only ever talks to rclone on the loopback address.
            .no_proxy()
            .redirect(reqwest::redirect::Policy::none())
            .timeout(Duration::from_secs(15))
            .build()
            .map_err(|e| DomainError::external("http client", e))?;
        Ok(Self {
            configs,
            program,
            listener: listener.to_owned(),
            http,
            port: Arc::default(),
        })
    }

    /// Asks rclone's listener where its sign-in link leads (a redirect to the
    /// provider). rclone may print the link a moment before it listens, so
    /// connection errors are retried briefly.
    async fn provider_page(&self, provider: CloudProvider, state: &str) -> Result<String, DomainError> {
        let url = format!("{}/auth?state={state}", self.listener);
        let mut tries = 0;
        let res = loop {
            match self.http.get(&url).send().await {
                Ok(res) => break res,
                Err(e) if e.is_connect() && tries < 20 => {
                    tries += 1;
                    tokio::time::sleep(Duration::from_millis(100)).await;
                }
                Err(e) => return Err(DomainError::external("rclone authorize", e)),
            }
        };
        let location = res
            .headers()
            .get(reqwest::header::LOCATION)
            .and_then(|v| v.to_str().ok())
            .unwrap_or_default();
        if !res.status().is_redirection()
            || location.len() > MAX_URL
            || !location.starts_with(provider.auth_url_prefix())
        {
            return Err(DomainError::external(
                "rclone authorize",
                format!("unexpected sign-in link (status {})", res.status()),
            ));
        }
        Ok(location.to_owned())
    }
}

#[async_trait]
impl Authorizer for RcloneAuthorizer {
    async fn begin(
        &self,
        provider: CloudProvider,
        client: Option<&OAuthClient>,
    ) -> Result<Box<dyn PendingAuthorization>, DomainError> {
        let permit = tokio::time::timeout(PORT_WAIT, self.port.clone().lock_owned())
            .await
            .map_err(|_| DomainError::Conflict("another sign-in is still finishing; try again".into()))?;
        self.configs.ensure_dir().await?;
        let mut cmd = Command::new(&self.program);
        cmd.arg("authorize").arg(provider.rclone_backend());
        if let Some(client) = client {
            // A Desktop-app client secret is not confidential (Google's own
            // words), so passing it as an argument is acceptable.
            cmd.arg(client.id()).arg(client.expose_secret());
        }
        let mut child = cmd
            .arg("--auth-no-open-browser")
            .arg("--config")
            .arg(self.configs.unused_config_path())
            .env("LC_ALL", "C")
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .kill_on_drop(true)
            .spawn()
            .map_err(|e| match e.kind() {
                std::io::ErrorKind::NotFound => DomainError::Unavailable("rclone"),
                _ => DomainError::external("rclone authorize", e),
            })?;
        let (Some(stdout), Some(stderr)) = (child.stdout.take(), child.stderr.take()) else {
            return Err(DomainError::external("rclone authorize", "no output pipes"));
        };
        let mut log = BufReader::new(stderr).lines();
        let found = tokio::time::timeout(LINK_LIMIT, async {
            while let Ok(Some(line)) = log.next_line().await {
                tracing::debug!("rclone authorize: {}", scrub_line(&line));
                if let Some(state) = authorize_link_state(&line) {
                    return Some(state);
                }
            }
            None
        })
        .await;
        // On any early return the child is dropped, and so killed.
        let Ok(Some(state)) = found else {
            return Err(DomainError::external(
                "rclone authorize",
                "it printed no sign-in link",
            ));
        };
        let auth_url = self.provider_page(provider, &state).await?;
        let cancel = CancellationToken::new();
        let (tx, ended) = oneshot::channel();
        tokio::spawn(own_process(child, stdout, log, cancel.clone(), permit, tx));
        Ok(Box::new(RclonePending {
            prompt: AuthorizationPrompt {
                auth_url,
                state,
                expires_in: SIGN_IN_LIMIT,
            },
            http: self.http.clone(),
            listener: self.listener.clone(),
            ended,
            _cancel: cancel.drop_guard(),
        }))
    }
}

/// Owns the `rclone authorize` process until it ends, is cancelled (the
/// pending sign-in was dropped) or times out, then reaps it and frees the port.
async fn own_process(
    mut child: tokio::process::Child,
    stdout: ChildStdout,
    mut log: Lines<BufReader<ChildStderr>>,
    cancel: CancellationToken,
    _port: OwnedMutexGuard<()>,
    tx: oneshot::Sender<Ended>,
) {
    let work = async {
        let read = async {
            let mut out = String::new();
            let _ = stdout.take(MAX_OUTPUT).read_to_string(&mut out).await;
            out
        };
        let drain = async {
            let mut tail = Vec::new();
            while let Ok(Some(line)) = log.next_line().await {
                let line = scrub_line(&line);
                tracing::debug!("rclone authorize: {line}");
                tail.push(line);
                if tail.len() > 20 {
                    tail.remove(0);
                }
            }
            tail
        };
        let (out, tail, status) = tokio::join!(read, drain, child.wait());
        status.map(|s| (out, tail, s)).map_err(|e| e.to_string())
    };
    let ended = tokio::select! {
        () = cancel.cancelled() => Err("the sign-in was cancelled".to_owned()),
        r = tokio::time::timeout(SIGN_IN_LIMIT, work) => r.unwrap_or_else(|_| Err("the sign-in expired".to_owned())),
    };
    // Kills it if it is still waiting, and reaps it either way.
    let _ = child.kill().await;
    let _ = tx.send(ended);
}

/// A sign-in waiting for the user. Dropping it stops rclone.
#[derive(Debug)]
struct RclonePending {
    prompt: AuthorizationPrompt,
    http: reqwest::Client,
    listener: String,
    ended: oneshot::Receiver<Ended>,
    _cancel: DropGuard,
}

#[async_trait]
impl PendingAuthorization for RclonePending {
    fn prompt(&self) -> &AuthorizationPrompt {
        &self.prompt
    }

    async fn complete(self: Box<Self>, callback: &AuthCallback) -> Result<OAuthToken, DomainError> {
        // Keeps the guard alive until the end: rclone must not be stopped meanwhile.
        let Self {
            http,
            listener,
            ended,
            _cancel,
            ..
        } = *self;
        let expired = || DomainError::Invalid("the sign-in expired; start again".into());
        // Rebuilt from validated values: the user's text never becomes the request.
        match http.get(format!("{listener}/?{}", callback.query())).send().await {
            Ok(res) if res.status().is_success() => {}
            Ok(res) => {
                return Err(DomainError::Invalid(format!(
                    "rclone refused the answer ({}); start again",
                    res.status()
                )));
            }
            Err(e) if e.is_connect() => return Err(expired()),
            Err(e) => return Err(DomainError::external("rclone authorize", e)),
        }
        let (out, tail, status) = match tokio::time::timeout(EXCHANGE_LIMIT, ended).await {
            Err(_) => return Err(DomainError::external("rclone authorize", "no token in time")),
            Ok(Err(_)) => return Err(expired()),
            Ok(Ok(Err(why))) => return Err(DomainError::Invalid(format!("{why}; start again"))),
            Ok(Ok(Ok(done))) => done,
        };
        if !status.success() {
            return Err(DomainError::Invalid(format!(
                "Google did not accept the sign-in: {}",
                exit_reason(&tail)
            )));
        }
        OAuthToken::parse(&out)
            .map_err(|_| DomainError::Invalid("rclone did not hand out a token; start again".into()))
    }
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]

    use std::os::unix::fs::PermissionsExt;
    use std::path::Path;

    use axum::Router;
    use axum::extract::RawQuery;
    use axum::http::{StatusCode, header};
    use axum::response::IntoResponse;
    use axum::routing::get;

    use super::*;

    /// Stands in for rclone's listener: `/auth` redirects to Google, `/`
    /// takes the answer.
    async fn fake_listener(answers: Arc<std::sync::Mutex<Vec<String>>>) -> String {
        let app = Router::new()
            .route(
                "/auth",
                get(|| async {
                    (
                        StatusCode::TEMPORARY_REDIRECT,
                        [(
                            header::LOCATION,
                            "https://accounts.google.com/o/oauth2/auth?state=Ab1",
                        )],
                    )
                        .into_response()
                }),
            )
            .route(
                "/",
                get(move |RawQuery(q): RawQuery| {
                    let answers = answers.clone();
                    async move {
                        answers.lock().unwrap().push(q.unwrap_or_default());
                        "Success!"
                    }
                }),
            );
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = listener.local_addr().unwrap();
        tokio::spawn(async move { axum::serve(listener, app).await.unwrap() });
        format!("http://{addr}")
    }

    /// A stand-in `rclone`: prints the link, then (after a moment) the token.
    fn fake_rclone(dir: &Path, token: &str, exit: i32) -> OsString {
        let path = dir.join("rclone");
        std::fs::write(
            &path,
            format!(
                "#!/bin/sh\n\
                 echo 'NOTICE: Please go to the following link: http://127.0.0.1:53682/auth?state=Ab1' >&2\n\
                 sleep 1\n\
                 echo 'Paste the following into your remote machine --->'\n\
                 echo '{token}'\n\
                 echo '<---End paste'\n\
                 echo 'ERROR : couldn'\\''t exchange: invalid_grant' >&2\n\
                 exit {exit}\n"
            ),
        )
        .unwrap();
        std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o755)).unwrap();
        path.into_os_string()
    }

    async fn authorizer(
        tmp: &Path,
        token: &str,
        exit: i32,
    ) -> (RcloneAuthorizer, Arc<std::sync::Mutex<Vec<String>>>) {
        let answers = Arc::default();
        let listener = fake_listener(Arc::clone(&answers)).await;
        let a = RcloneAuthorizer::with_program(
            RcloneConfigDir::new(tmp.join("cloud-drives")),
            fake_rclone(tmp, token, exit),
            &listener,
        )
        .unwrap();
        (a, answers)
    }

    #[tokio::test]
    async fn signs_in_through_the_copied_address() {
        let tmp = tempfile::tempdir().unwrap();
        let (a, answers) = authorizer(
            tmp.path(),
            r#"{"access_token":"ya29.x","refresh_token":"1//y"}"#,
            0,
        )
        .await;
        let pending = a.begin(CloudProvider::GoogleDrive, None).await.unwrap();
        assert_eq!(pending.prompt().state, "Ab1");
        assert!(
            pending
                .prompt()
                .auth_url
                .starts_with("https://accounts.google.com/")
        );
        let cb = AuthCallback::parse("http://127.0.0.1:53682/?state=Ab1&code=4/xyz", "Ab1").unwrap();
        let token = pending.complete(&cb).await.unwrap();
        assert_eq!(
            token.expose(),
            r#"{"access_token":"ya29.x","refresh_token":"1//y"}"#
        );
        assert_eq!(*answers.lock().unwrap(), ["state=Ab1&code=4%2Fxyz"]);
    }

    #[tokio::test]
    async fn a_failed_exchange_says_why() {
        let tmp = tempfile::tempdir().unwrap();
        let (a, _) = authorizer(tmp.path(), "", 1).await;
        let pending = a.begin(CloudProvider::GoogleDrive, None).await.unwrap();
        let cb = AuthCallback::parse("state=Ab1&code=c", "Ab1").unwrap();
        let e = pending.complete(&cb).await.unwrap_err();
        assert!(e.to_string().contains("invalid_grant"), "{e}");
    }

    #[tokio::test]
    async fn dropping_a_sign_in_frees_the_port_for_the_next() {
        let tmp = tempfile::tempdir().unwrap();
        let (a, _) = authorizer(tmp.path(), r#"{"access_token":"a","refresh_token":"r"}"#, 0).await;
        let first = a.begin(CloudProvider::GoogleDrive, None).await.unwrap();
        drop(first);
        // Would wait PORT_WAIT and fail if the first process kept the port.
        let second = tokio::time::timeout(Duration::from_secs(5), a.begin(CloudProvider::GoogleDrive, None))
            .await
            .unwrap();
        assert!(second.is_ok());
    }

    #[tokio::test]
    async fn missing_rclone_is_unavailable() {
        let tmp = tempfile::tempdir().unwrap();
        let a = RcloneAuthorizer::with_program(
            RcloneConfigDir::new(tmp.path().join("c")),
            "lar-no-such-rclone".into(),
            LISTENER,
        )
        .unwrap();
        assert!(matches!(
            a.begin(CloudProvider::GoogleDrive, None).await,
            Err(DomainError::Unavailable("rclone"))
        ));
    }
}
