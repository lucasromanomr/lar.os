use std::time::Duration;

use async_trait::async_trait;
use lar_domain::DomainError;
use lar_domain::notifications::{Message, NewNotification, Target, WebhookSender};

use super::webhook_payload::{Body, post};

/// Posts notifications over HTTP with reqwest. Redirects are not followed, so
/// a webhook cannot bounce the request (and its secret path) somewhere else.
#[derive(Debug, Clone)]
pub struct HttpWebhookSender {
    client: reqwest::Client,
}

impl HttpWebhookSender {
    pub fn new() -> Result<Self, DomainError> {
        // reqwest is built without a default TLS provider; ring is the one LarOS installs.
        #[allow(deprecated)]
        let _ = rustls::crypto::ring::default_provider().install_default();
        let client = reqwest::Client::builder()
            .user_agent("LarOS-notifications")
            .connect_timeout(Duration::from_secs(10))
            .timeout(Duration::from_secs(20))
            .redirect(reqwest::redirect::Policy::none())
            .build()
            .map_err(|e| DomainError::external("webhook client", e))?;
        Ok(Self { client })
    }
}

#[async_trait]
impl WebhookSender for HttpWebhookSender {
    async fn send(&self, target: &Target, n: &NewNotification, m: &Message) -> Result<(), DomainError> {
        let p = post(target, n, m).ok_or_else(|| DomainError::Invalid("email is not a webhook".into()))?;
        let req = self.client.post(&p.url).query(&p.query);
        let req = match p.body {
            Body::Json(v) => req.json(&v),
            Body::Text(t) => req.header("content-type", "text/plain; charset=utf-8").body(t),
        };
        // The error text of reqwest can hold the URL, and with it the secret: keep only the kind.
        let res = req.send().await.map_err(|e| {
            let what = if e.is_timeout() {
                "timed out"
            } else if e.is_connect() {
                "could not connect"
            } else {
                "request failed"
            };
            DomainError::external("webhook", format!("{} {what}", target.summary()))
        })?;
        let status = res.status();
        if status.is_success() {
            return Ok(());
        }
        let detail = res.text().await.unwrap_or_default();
        let detail: String = detail.chars().take(200).collect();
        Err(DomainError::external(
            "webhook",
            format!("{} answered {status}: {detail}", target.summary()),
        ))
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use axum::Router;
    use axum::routing::post as route_post;
    use lar_domain::notifications::{Category, Level, WebhookFormat, WebhookUrl};
    use tokio::net::TcpListener;
    use tokio::sync::mpsc;

    use super::*;

    async fn serve(status: u16) -> (String, mpsc::Receiver<String>) {
        let (tx, rx) = mpsc::channel(4);
        let app = Router::new().route(
            "/hook",
            route_post(move |body: String| {
                let tx = tx.clone();
                async move {
                    tx.send(body).await.unwrap();
                    axum::http::StatusCode::from_u16(status).unwrap()
                }
            }),
        );
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = listener.local_addr().unwrap();
        tokio::spawn(async move { axum::serve(listener, app).await.unwrap() });
        (format!("http://{addr}/hook"), rx)
    }

    fn sample() -> (NewNotification, Message) {
        (
            NewNotification::new(Category::System, Level::Info, "notification_test", "test"),
            Message {
                title: "Teste".into(),
                body: "Funciona".into(),
            },
        )
    }

    #[tokio::test]
    async fn posts_the_payload() {
        let (url, mut rx) = serve(204).await;
        let target = Target::Webhook {
            url: WebhookUrl::parse(&url).unwrap(),
            format: WebhookFormat::Generic,
        };
        let (n, m) = sample();
        HttpWebhookSender::new()
            .unwrap()
            .send(&target, &n, &m)
            .await
            .unwrap();
        assert!(rx.recv().await.unwrap().contains("\"title\":\"Teste\""));
    }

    #[tokio::test]
    async fn reports_refusals_without_the_secret_path() {
        let (url, _rx) = serve(403).await;
        let target = Target::Webhook {
            url: WebhookUrl::parse(&url).unwrap(),
            format: WebhookFormat::Slack,
        };
        let (n, m) = sample();
        let e = HttpWebhookSender::new()
            .unwrap()
            .send(&target, &n, &m)
            .await
            .unwrap_err()
            .to_string();
        assert!(e.contains("403"), "{e}");
        assert!(!e.contains("/hook"), "{e}");
    }
}
