//! Masks credential values in free text without consuming neighboring operations.

use std::borrow::Cow;

use super::{HIDDEN, key, url};

pub(super) fn mask(text: &str) -> Cow<'_, str> {
    let mut output = String::new();
    let mut offset = 0;
    let mut copied = 0;
    while offset < text.len() {
        let tail = &text[offset..];
        let name_len = tail
            .bytes()
            .take_while(|b| b.is_ascii_alphanumeric() || b"._-+".contains(b))
            .count();
        if name_len == 0 {
            offset += tail.chars().next().map_or(1, char::len_utf8);
            continue;
        }
        let (name, after) = tail.split_at(name_len);
        let previous = text[..offset].chars().next_back();
        let boundary = previous.is_none_or(|c| word_end(c) || matches!(c, '=' | ':' | '?' | '#'));
        if boundary {
            if after.starts_with("://") {
                if let Some((end, preview)) = url_span(tail, previous) {
                    output.push_str(&text[copied..offset]);
                    output.push_str(&preview);
                    offset += end;
                    copied = offset;
                    continue;
                }
            } else if let Some(value) = credential(name, after_name(after, previous)) {
                let value_start = text.len() - value.len();
                match value_span(value) {
                    ValueSpan::Mask(start, end) => {
                        output.push_str(&text[copied..value_start + start]);
                        output.push_str(HIDDEN);
                        copied = value_start + end;
                        offset = copied;
                        continue;
                    }
                    ValueSpan::Show(end) => {
                        offset = value_start + end;
                        continue;
                    }
                    ValueSpan::Empty => {}
                }
            }
        }
        offset += name_len;
    }
    if copied == 0 {
        return Cow::Borrowed(text);
    }
    output.push_str(&text[copied..]);
    Cow::Owned(output)
}

fn after_name(after: &str, previous: Option<char>) -> &str {
    if let Some(quote @ ('\'' | '"')) = previous {
        after.strip_prefix(quote).unwrap_or(after)
    } else {
        after
    }
}

fn url_span(tail: &str, previous: Option<char>) -> Option<(usize, String)> {
    // Within quotes, '&' can separate URL parameters without starting a shell operation.
    if let Some(quote @ ('\'' | '"')) = previous
        && let Some(end) = tail.find(quote)
        && let Some(preview) = url::preview(&tail[..end], false)
    {
        return Some((end, preview));
    }
    let end = tail.find(word_end).unwrap_or(tail.len());
    url::preview(&tail[..end], false).map(|preview| (end, preview))
}

fn credential<'a>(name: &str, after: &'a str) -> Option<&'a str> {
    let trimmed = after.trim_start_matches(horizontal_space);
    if key::secret(name)
        && let Some(value) = trimmed.strip_prefix(['=', ':'])
    {
        let value = value.trim_start_matches(horizontal_space);
        return Some(after_scheme(value).unwrap_or(value));
    }
    (is_auth_scheme(name) && trimmed.len() < after.len()).then_some(trimmed)
}

fn after_scheme(value: &str) -> Option<&str> {
    for len in [5, 6] {
        if let Some((scheme, rest)) = value.split_at_checked(len)
            && is_auth_scheme(scheme)
            && rest.starts_with(horizontal_space)
        {
            return Some(rest.trim_start_matches(horizontal_space));
        }
    }
    None
}

fn is_auth_scheme(text: &str) -> bool {
    text.eq_ignore_ascii_case("bearer") || text.eq_ignore_ascii_case("basic")
}

fn horizontal_space(c: char) -> bool {
    matches!(c, ' ' | '\t')
}

enum ValueSpan {
    Mask(usize, usize),
    Show(usize),
    Empty,
}

fn value_span(value: &str) -> ValueSpan {
    let Some(first) = value.chars().next() else {
        return ValueSpan::Empty;
    };
    if matches!(first, '\'' | '"') {
        let mut escaped = false;
        for (index, c) in value.char_indices().skip(1) {
            if c == first && !escaped {
                let inner = &value[1..index];
                return if !inner.is_empty() && quoted_literal(inner) {
                    ValueSpan::Mask(1, index)
                } else {
                    // Rescanning a rejected quoted span could mask an operation inside it.
                    ValueSpan::Show(index + 1)
                };
            }
            escaped = c == '\\' && !escaped;
        }
        return ValueSpan::Show(value.len());
    }
    let end = value.find(word_end).unwrap_or(value.len());
    if end > 0 {
        ValueSpan::Mask(0, end)
    } else {
        ValueSpan::Empty
    }
}

fn quoted_literal(value: &str) -> bool {
    !value.contains(['\r', '\n', '`'])
        && !value.contains("$(")
        && !value.contains("${")
        && !(value.contains([';', '|', '&', '<', '>'])
            && value.contains(|c: char| c.is_whitespace() || matches!(c, '\'' | '"')))
}

fn word_end(c: char) -> bool {
    c.is_whitespace()
        || matches!(
            c,
            '\'' | '"' | ';' | '&' | '|' | ',' | '<' | '>' | '`' | '(' | ')'
        )
}

pub(super) fn ambiguous(text: &str) -> bool {
    text.contains(HIDDEN) || has_controls(text)
}

pub(super) fn has_controls(text: &str) -> bool {
    text.chars().any(|c| {
        matches!(c, '\u{061C}' | '\u{200E}' | '\u{200F}' | '\u{202A}'..='\u{202E}' | '\u{2066}'..='\u{2069}')
            || c.is_control() && !matches!(c, '\r' | '\n' | '\t')
    })
}
