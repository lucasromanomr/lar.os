//! Strict query parsing for the two app-entry protocol paths.

use axum::http::Uri;
use base64::Engine;
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use lar_application::gateway::{AppEntryTicket, AppEntryTickets};
use lar_domain::auth::SessionToken;

const MAX_QUERY_BYTES: usize = 8 * 1024;

pub(super) fn query<const N: usize>(uri: &Uri, fields: [&str; N]) -> Option<[String; N]> {
    let mut values: [Option<String>; N] = std::array::from_fn(|_| None);
    for part in parts(uri)? {
        let (key, raw) = part.split_once('=')?;
        let key = decode(key)?;
        let index = fields.iter().position(|field| *field == key)?;
        if values[index].replace(decode(raw)?).is_some() {
            return None;
        }
    }
    let values: Vec<_> = values.into_iter().collect::<Option<_>>()?;
    values.try_into().ok()
}

pub(super) fn read_ticket(uri: &Uri, tickets: &AppEntryTickets) -> Option<AppEntryTicket> {
    let mut count = 0;
    let mut claims = None;
    // Burn every well-formed presentation even if another query field is malformed
    // or repeated. Only a query with one ticket can finish the exchange.
    for (key, value) in uri.query()?.split('&').filter_map(|part| part.split_once('=')) {
        if key.len() <= 18 && decode(key).as_deref() == Some("ticket") {
            count += 1;
            if value.len() <= 129
                && let Some(token) = decode(value).and_then(|s| token(&s))
            {
                claims = tickets.take(&token);
            }
        }
    }
    (count == 1).then_some(claims).flatten()
}

fn parts(uri: &Uri) -> Option<impl Iterator<Item = &str>> {
    let query = uri.query()?;
    (query.len() <= MAX_QUERY_BYTES).then(|| query.split('&'))
}

fn decode(input: &str) -> Option<String> {
    let mut bytes = input.bytes();
    while let Some(b) = bytes.next() {
        if b == b'%'
            && !(bytes.next().is_some_and(|b| b.is_ascii_hexdigit())
                && bytes.next().is_some_and(|b| b.is_ascii_hexdigit()))
        {
            return None;
        }
    }
    let form = input.replace('+', " ");
    let decoded = percent_encoding::percent_decode_str(&form).decode_utf8().ok()?;
    (!decoded.chars().any(char::is_control)).then(|| decoded.into_owned())
}

pub(super) fn bytes(value: &str) -> Option<[u8; 32]> {
    if value.len() != 43 {
        return None;
    }
    URL_SAFE_NO_PAD.decode(value).ok()?.try_into().ok()
}

pub(super) fn token(value: &str) -> Option<SessionToken> {
    bytes(value).map(SessionToken::from_bytes)
}
