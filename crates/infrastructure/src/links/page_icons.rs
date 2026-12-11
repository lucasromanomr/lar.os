//! Finds the icon a web page names in its HTML (`<link rel="icon" href=...>`), without a full
//! HTML parser: only `<link>` tags and their attributes are read.

/// The best icon address the page names, as written (relative or absolute), or `None`.
///
/// Preference: an `apple-touch-icon` (large and square), then the `icon` with the largest
/// declared size (`any`, as SVGs declare, counts as largest), then the first `icon`.
pub fn best_icon_href(html: &str) -> Option<String> {
    let head = &html[..floor_char_boundary(html, 256 * 1024)];
    let lower = head.to_ascii_lowercase();
    let mut best: Option<(u32, String)> = None;
    let mut from = 0;
    while let Some(found) = lower[from..].find("<link") {
        let start = from + found + "<link".len();
        let end = lower[start..].find('>').map_or(lower.len(), |e| start + e);
        from = end;
        let attrs = attributes(&head[start..end]);
        let get = |name: &str| attrs.iter().find(|(k, _)| k == name).map(|(_, v)| v.as_str());
        let (Some(rel), Some(href)) = (get("rel"), get("href")) else {
            continue;
        };
        let rels: Vec<String> = rel
            .split_ascii_whitespace()
            .map(str::to_ascii_lowercase)
            .collect();
        let rank = if rels.iter().any(|r| r.starts_with("apple-touch-icon")) {
            100_000
        } else if rels.iter().any(|r| r == "icon") {
            largest_size(get("sizes").unwrap_or_default())
        } else {
            continue;
        };
        let href = decode_entities(href.trim());
        if href.is_empty() || href.starts_with("data:") {
            continue;
        }
        if best.as_ref().is_none_or(|(r, _)| rank > *r) {
            best = Some((rank, href));
        }
    }
    best.map(|(_, href)| href)
}

/// Largest edge in a `sizes` attribute ("16x16 32x32" → 32, "any" → 10 000, none → 1).
fn largest_size(sizes: &str) -> u32 {
    sizes
        .split_ascii_whitespace()
        .map(|s| {
            if s.eq_ignore_ascii_case("any") {
                10_000
            } else {
                s.split(['x', 'X'])
                    .next()
                    .and_then(|n| n.parse().ok())
                    .unwrap_or(1)
            }
        })
        .max()
        .unwrap_or(1)
}

/// `name=value` pairs of a tag's inside, names in lower case; values quoted or bare.
fn attributes(tag: &str) -> Vec<(String, String)> {
    let mut out = Vec::new();
    let mut rest = tag.trim_start_matches('/');
    loop {
        rest = rest.trim_start_matches(|c: char| c.is_ascii_whitespace() || c == '/');
        let name_end = rest
            .find(|c: char| c == '=' || c.is_ascii_whitespace() || c == '/')
            .unwrap_or(rest.len());
        if name_end == 0 {
            break;
        }
        let name = rest[..name_end].to_ascii_lowercase();
        rest = rest[name_end..].trim_start();
        let Some(after_eq) = rest.strip_prefix('=') else {
            out.push((name, String::new()));
            continue;
        };
        let after_eq = after_eq.trim_start();
        let (value, next) = match after_eq.chars().next() {
            Some(q @ ('"' | '\'')) => {
                let body = &after_eq[1..];
                let close = body.find(q).unwrap_or(body.len());
                (&body[..close], body.get(close + 1..).unwrap_or_default())
            }
            _ => {
                let end = after_eq
                    .find(|c: char| c.is_ascii_whitespace())
                    .unwrap_or(after_eq.len());
                (&after_eq[..end], &after_eq[end..])
            }
        };
        out.push((name, value.to_owned()));
        rest = next;
    }
    out
}

/// The few entities an address may carry in HTML.
fn decode_entities(s: &str) -> String {
    s.replace("&amp;", "&")
        .replace("&#38;", "&")
        .replace("&quot;", "\"")
        .replace("&#39;", "'")
}

/// The largest index ≤ `max` that splits `s` on a character boundary.
fn floor_char_boundary(s: &str, max: usize) -> usize {
    let mut i = max.min(s.len());
    while !s.is_char_boundary(i) {
        i -= 1;
    }
    i
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn prefers_touch_icons_then_the_largest_icon() {
        let html = r#"<html><head>
            <LINK rel="stylesheet" href="/a.css">
            <link rel="icon" sizes="16x16" href="/16.png">
            <link href='/32.png' rel='shortcut icon' sizes='32x32'/>
            <link rel=icon href=/plain.ico>
        </head></html>"#;
        assert_eq!(best_icon_href(html).as_deref(), Some("/32.png"));
        let touch = format!(r#"{html}<link rel="apple-touch-icon" href="/touch.png?a=1&amp;b=2">"#);
        assert_eq!(best_icon_href(&touch).as_deref(), Some("/touch.png?a=1&b=2"));
        let svg = r#"<link rel="icon" href="/x.ico"><link rel="icon" type="image/svg+xml" sizes="any" href="/x.svg">"#;
        assert_eq!(best_icon_href(svg).as_deref(), Some("/x.svg"));
    }

    #[test]
    fn ignores_pages_without_usable_icons() {
        assert_eq!(best_icon_href("<html><body>hi</body></html>"), None);
        assert_eq!(
            best_icon_href(r#"<link rel="icon" href="data:image/png;base64,AA">"#),
            None
        );
        assert_eq!(best_icon_href(r#"<link rel="icon">"#), None);
        assert_eq!(
            best_icon_href("<link rel=\"icon\" href=\"/é.png\""),
            Some("/é.png".into())
        );
    }
}
