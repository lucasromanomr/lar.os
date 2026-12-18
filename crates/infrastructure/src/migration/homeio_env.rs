//! Reading the previous installation's `.env` file and filling `${VAR}` references the way Compose would.

use std::collections::HashMap;

/// `KEY=value` lines; quotes, `export ` and comments are handled, nothing is expanded.
pub fn parse(text: &str) -> HashMap<String, String> {
    text.lines()
        .filter_map(|line| {
            let line = line.trim();
            let line = line.strip_prefix("export ").unwrap_or(line);
            if line.starts_with('#') {
                return None;
            }
            let (key, value) = line.split_once('=')?;
            Some((key.trim().to_owned(), unquote(value.trim())))
        })
        .filter(|(key, _)| !key.is_empty())
        .collect()
}

fn unquote(value: &str) -> String {
    if let Some(rest) = value.strip_prefix('\'')
        && let Some(end) = rest.find('\'')
    {
        return rest[..end].to_owned();
    }
    if let Some(rest) = value.strip_prefix('"') {
        // Double quotes allow \" \\ and \n inside; the first unescaped quote ends the value.
        let mut out = String::new();
        let mut chars = rest.chars();
        while let Some(c) = chars.next() {
            match c {
                '"' => return out,
                '\\' => match chars.next() {
                    Some('n') => out.push('\n'),
                    Some(other) => out.push(other),
                    None => break,
                },
                c => out.push(c),
            }
        }
        // No closing quote: keep the text as written.
        return value.to_owned();
    }
    // Unquoted values end at an inline comment.
    match value.find(" #") {
        Some(end) => value[..end].trim_end().to_owned(),
        None => value.to_owned(),
    }
}

/// Replaces `$NAME`, `${NAME}`, `${NAME:-default}` and `${NAME-default}` for names in `vars`.
/// Unknown names, other forms and `$$` are left untouched for Compose to handle.
pub fn interpolate(text: &str, vars: &HashMap<String, String>) -> String {
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(at) = rest.find('$') {
        out.push_str(&rest[..at]);
        let after = &rest[at + 1..];
        let (replacement, used) = if after.starts_with('$') {
            (None, 1)
        } else if let Some(body) = after.strip_prefix('{') {
            match body.find('}') {
                Some(end) => (braced(&body[..end], vars), end + 2),
                None => (None, 0),
            }
        } else {
            let len = after
                .char_indices()
                .find(|&(i, c)| !(c == '_' || c.is_ascii_alphabetic() || (i > 0 && c.is_ascii_digit())))
                .map_or(after.len(), |(i, _)| i);
            (vars.get(&after[..len]).cloned().filter(|_| len > 0), len)
        };
        match replacement {
            Some(value) => out.push_str(&value),
            None => out.push_str(&rest[at..at + 1 + used]),
        }
        rest = &after[used..];
    }
    out.push_str(rest);
    out
}

fn braced(body: &str, vars: &HashMap<String, String>) -> Option<String> {
    let (name, default, if_empty) = match body.find(['-', ':', '?', '+']) {
        None => (body, None, false),
        Some(i) if body[i..].starts_with(":-") => (&body[..i], Some(&body[i + 2..]), true),
        Some(i) if body[i..].starts_with('-') => (&body[..i], Some(&body[i + 1..]), false),
        Some(_) => return None,
    };
    let value = vars.get(name)?;
    match default {
        Some(default) if if_empty && value.is_empty() => Some(default.to_owned()),
        _ => Some(value.clone()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_the_install_env_file() {
        let env = parse(
            "# comment\nDATABASE_URL=\"postgresql://u:p@127.0.0.1:5432/home_server\"\n\
             STORE_STACKS_ROOT=/var/lib/home-server/stacks  # Stack files\n\
             export FILES_ROOT='/DATA'\nEMPTY=\nnot a line\nPASSWORD=\"ab\\\"cd\\\\e\" # note\n",
        );
        assert_eq!(env["DATABASE_URL"], "postgresql://u:p@127.0.0.1:5432/home_server");
        assert_eq!(env["STORE_STACKS_ROOT"], "/var/lib/home-server/stacks");
        assert_eq!(env["FILES_ROOT"], "/DATA");
        assert_eq!(env["EMPTY"], "");
        assert_eq!(env["PASSWORD"], "ab\"cd\\e");
        assert_eq!(env.len(), 5);
    }

    #[test]
    fn fills_known_variables_only() {
        let vars = HashMap::from([
            ("PORT".to_owned(), "8096".to_owned()),
            ("TZ".to_owned(), String::new()),
        ]);
        let text = "p: ${PORT}:8096 $PORT ${TZ:-UTC} ${TZ-UTC} ${MISSING:-x} $$PORT ${PORT:?err} $1 ${open";
        assert_eq!(
            interpolate(text, &vars),
            "p: 8096:8096 8096 UTC  ${MISSING:-x} $$PORT ${PORT:?err} $1 ${open"
        );
    }
}
