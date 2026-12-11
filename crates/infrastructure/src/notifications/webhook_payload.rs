//! How each webhook service wants a notification shaped. Pure, so every shape
//! is tested without a network.

use lar_domain::notifications::{Level, Message, NewNotification, Target, WebhookFormat};
use serde_json::{Map, Value, json};

/// Telegram's Bot API, where `sendMessage` lives.
const TELEGRAM_API: &str = "https://api.telegram.org";
/// Discord refuses messages longer than this.
const DISCORD_MAX: usize = 2000;

/// One HTTP POST, ready to send.
#[derive(Debug, PartialEq)]
pub(super) struct Post {
    pub url: String,
    pub query: Vec<(&'static str, String)>,
    pub body: Body,
}

#[derive(Debug, PartialEq)]
pub(super) enum Body {
    Json(Value),
    Text(String),
}

/// The request for `target`; `None` for email, which is not a webhook.
pub(super) fn post(target: &Target, n: &NewNotification, m: &Message) -> Option<Post> {
    let text = format!("{}\n{}", m.title, m.body);
    let (url, query, body) = match target {
        Target::Email { .. } => return None,
        Target::Telegram { bot_token, chat_id } => (
            format!("{TELEGRAM_API}/bot{bot_token}/sendMessage"),
            Vec::new(),
            Body::Json(json!({ "chat_id": chat_id, "text": text, "disable_web_page_preview": true })),
        ),
        Target::Webhook { url, format } => {
            let url = url.expose().to_owned();
            match format {
                WebhookFormat::Generic => (url, Vec::new(), Body::Json(generic(n, m))),
                WebhookFormat::Discord => {
                    let content = clip(&format!("**{}**\n{}", m.title, m.body), DISCORD_MAX);
                    (url, Vec::new(), Body::Json(json!({ "content": content })))
                }
                WebhookFormat::Slack => (
                    url,
                    Vec::new(),
                    Body::Json(json!({ "text": format!("*{}*\n{}", m.title, m.body) })),
                ),
                // Query parameters carry UTF-8 safely, unlike ntfy's header form.
                WebhookFormat::Ntfy => (
                    url,
                    vec![
                        ("title", m.title.clone()),
                        ("priority", ntfy_priority(n.level).to_owned()),
                        ("tags", n.category.as_str().to_owned()),
                    ],
                    Body::Text(m.body.clone()),
                ),
            }
        }
    };
    Some(Post { url, query, body })
}

/// Every field, for receivers that build their own message.
fn generic(n: &NewNotification, m: &Message) -> Value {
    let params: Map<String, Value> = n
        .params
        .iter()
        .map(|(k, v)| (k.clone(), Value::String(v.clone())))
        .collect();
    json!({
        "title": m.title,
        "body": m.body,
        "level": n.level.as_str(),
        "category": n.category.as_str(),
        "code": n.code,
        "params": params,
        "message": n.message,
        "source": "LarOS",
    })
}

fn ntfy_priority(level: Level) -> &'static str {
    match level {
        Level::Info => "3",
        Level::Warning => "4",
        Level::Critical => "5",
    }
}

fn clip(s: &str, max: usize) -> String {
    if s.chars().count() <= max {
        return s.to_owned();
    }
    let mut out: String = s.chars().take(max - 1).collect();
    out.push('…');
    out
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use lar_domain::notifications::{Category, EmailAddress, WebhookUrl};

    use super::*;

    fn n() -> (NewNotification, Message) {
        let n = NewNotification::new(
            Category::Disks,
            Level::Critical,
            "disk_health_worse",
            "sda failing",
        )
        .with("disk", "sda");
        (
            n,
            Message {
                title: "Disco sda falhando".into(),
                body: "Troque o disco.".into(),
            },
        )
    }

    fn hook(format: WebhookFormat) -> Target {
        Target::Webhook {
            url: WebhookUrl::parse("https://h.example.com/x?k=1").unwrap(),
            format,
        }
    }

    #[test]
    fn generic_carries_every_field() {
        let (n, m) = n();
        let p = post(&hook(WebhookFormat::Generic), &n, &m).unwrap();
        assert_eq!(p.url, "https://h.example.com/x?k=1");
        let Body::Json(v) = p.body else { panic!() };
        assert_eq!(v["code"], "disk_health_worse");
        assert_eq!(v["params"]["disk"], "sda");
        assert_eq!(v["level"], "critical");
        assert_eq!(v["title"], "Disco sda falhando");
    }

    #[test]
    fn chat_services_get_their_shapes() {
        let (n, m) = n();
        let Body::Json(d) = post(&hook(WebhookFormat::Discord), &n, &m).unwrap().body else {
            panic!()
        };
        assert_eq!(d["content"], "**Disco sda falhando**\nTroque o disco.");
        let Body::Json(s) = post(&hook(WebhookFormat::Slack), &n, &m).unwrap().body else {
            panic!()
        };
        assert_eq!(s["text"], "*Disco sda falhando*\nTroque o disco.");
        let ntfy = post(&hook(WebhookFormat::Ntfy), &n, &m).unwrap();
        assert_eq!(ntfy.body, Body::Text("Troque o disco.".into()));
        assert!(ntfy.query.contains(&("priority", "5".into())));
        let t = Target::telegram("123456:ABCdefGHIjklMNOpqrSTUvwx", "-42").unwrap();
        let tg = post(&t, &n, &m).unwrap();
        assert_eq!(
            tg.url,
            "https://api.telegram.org/bot123456:ABCdefGHIjklMNOpqrSTUvwx/sendMessage"
        );
        let Body::Json(v) = tg.body else { panic!() };
        assert_eq!(v["chat_id"], "-42");
    }

    #[test]
    fn email_is_not_a_webhook_and_discord_is_clipped() {
        let (n, mut m) = n();
        assert!(
            post(
                &Target::Email {
                    to: EmailAddress::parse("a@b.com").unwrap()
                },
                &n,
                &m
            )
            .is_none()
        );
        m.body = "x".repeat(3000);
        let Body::Json(d) = post(&hook(WebhookFormat::Discord), &n, &m).unwrap().body else {
            panic!()
        };
        assert_eq!(d["content"].as_str().unwrap().chars().count(), DISCORD_MAX);
    }
}
