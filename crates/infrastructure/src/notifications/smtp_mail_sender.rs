use std::time::Duration;

use async_trait::async_trait;
use lar_domain::DomainError;
use lar_domain::notifications::{EmailAddress, MailSender, Message, SmtpSecurity, SmtpSettings};
use lettre::message::header::ContentType;
use lettre::transport::smtp::authentication::Credentials;
use lettre::transport::smtp::client::{Tls, TlsParameters};
use lettre::{AsyncSmtpTransport, AsyncTransport, Tokio1Executor};

/// Sends email with lettre, one connection per message (notifications are rare).
#[derive(Debug, Clone, Default)]
pub struct SmtpMailSender;

impl SmtpMailSender {
    pub fn new() -> Self {
        Self
    }
}

fn smtp_error(e: impl std::fmt::Display) -> DomainError {
    DomainError::external("smtp", e.to_string())
}

fn transport(s: &SmtpSettings) -> Result<AsyncSmtpTransport<Tokio1Executor>, DomainError> {
    #[allow(deprecated)]
    let _ = rustls::crypto::ring::default_provider().install_default();
    let tls = || TlsParameters::new(s.host.clone()).map_err(smtp_error);
    let tls = match s.security {
        SmtpSecurity::StartTls => Tls::Required(tls()?),
        SmtpSecurity::Tls => Tls::Wrapper(tls()?),
        SmtpSecurity::None => Tls::None,
    };
    let mut builder = AsyncSmtpTransport::<Tokio1Executor>::builder_dangerous(&s.host)
        .port(s.port)
        .tls(tls)
        .timeout(Some(Duration::from_secs(20)));
    if let Some(user) = &s.username {
        builder = builder.credentials(Credentials::new(
            user.clone(),
            s.password.clone().unwrap_or_default(),
        ));
    }
    Ok(builder.build())
}

#[async_trait]
impl MailSender for SmtpMailSender {
    async fn send(
        &self,
        smtp: &SmtpSettings,
        to: &EmailAddress,
        message: &Message,
    ) -> Result<(), DomainError> {
        let from = format!("LarOS <{}>", smtp.from).parse().map_err(smtp_error)?;
        let email = lettre::Message::builder()
            .from(from)
            .to(to.as_str().parse().map_err(smtp_error)?)
            .subject(&message.title)
            .header(ContentType::TEXT_PLAIN)
            .body(message.body.clone())
            .map_err(smtp_error)?;
        transport(smtp)?.send(email).await.map_err(smtp_error)?;
        Ok(())
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader};
    use tokio::net::TcpListener;

    use super::*;

    /// A tiny SMTP server that accepts one message and hands back its data.
    async fn server() -> (u16, tokio::task::JoinHandle<String>) {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let port = listener.local_addr().unwrap().port();
        let task = tokio::spawn(async move {
            let (sock, _) = listener.accept().await.unwrap();
            let (r, mut w) = sock.into_split();
            let mut lines = BufReader::new(r).lines();
            w.write_all(b"220 test ESMTP\r\n").await.unwrap();
            let mut data = String::new();
            let mut in_data = false;
            while let Some(line) = lines.next_line().await.unwrap() {
                if in_data {
                    if line == "." {
                        in_data = false;
                        w.write_all(b"250 queued\r\n").await.unwrap();
                    } else {
                        data.push_str(&line);
                        data.push('\n');
                    }
                    continue;
                }
                let reply: &[u8] = match line.split(' ').next().unwrap_or("").to_ascii_uppercase().as_str() {
                    "EHLO" | "HELO" => b"250 test\r\n",
                    "DATA" => {
                        in_data = true;
                        b"354 go\r\n"
                    }
                    "QUIT" => {
                        w.write_all(b"221 bye\r\n").await.unwrap();
                        break;
                    }
                    _ => b"250 ok\r\n",
                };
                w.write_all(reply).await.unwrap();
            }
            data
        });
        (port, task)
    }

    #[tokio::test]
    async fn delivers_a_plain_text_message() {
        let (port, task) = server().await;
        let smtp = SmtpSettings::new(
            "127.0.0.1",
            port,
            SmtpSecurity::None,
            None,
            None,
            EmailAddress::parse("lar@example.com").unwrap(),
        )
        .unwrap();
        let m = Message {
            title: "Disco falhando".into(),
            body: "Troque o disco sda.".into(),
        };
        SmtpMailSender::new()
            .send(&smtp, &EmailAddress::parse("me@example.com").unwrap(), &m)
            .await
            .unwrap();
        let data = task.await.unwrap();
        assert!(data.contains("To: me@example.com"), "{data}");
        assert!(data.contains("Subject:"), "{data}");
    }

    #[tokio::test]
    async fn reports_an_unreachable_server() {
        let smtp = SmtpSettings::new(
            "127.0.0.1",
            1,
            SmtpSecurity::None,
            None,
            None,
            EmailAddress::parse("lar@example.com").unwrap(),
        )
        .unwrap();
        let m = Message {
            title: "t".into(),
            body: "b".into(),
        };
        let e = SmtpMailSender::new()
            .send(&smtp, &EmailAddress::parse("me@example.com").unwrap(), &m)
            .await
            .unwrap_err();
        assert!(matches!(e, DomainError::External { what: "smtp", .. }), "{e:?}");
    }
}
