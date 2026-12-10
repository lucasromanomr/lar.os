//! `$Name` / `${Name}` replacement for the variables the LarOS itself defines.

/// Replaces `$Name` and `${Name}` for the given names only, so Compose still
/// sees every other variable. `$$` is Compose's escaped dollar and stays; a
/// value's own `$` is escaped so Compose does not expand it again.
pub(super) fn substitute(text: &str, vars: &[(String, String)]) -> String {
    let lookup = |name: &str| {
        vars.iter()
            .find(|(k, _)| k == name)
            .map(|(_, v)| v.replace('$', "$$"))
    };
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(at) = rest.find('$') {
        out.push_str(&rest[..at]);
        let after = &rest[at + 1..];
        if let Some(tail) = after.strip_prefix('$') {
            out.push_str("$$");
            rest = tail;
        } else if let Some(braced) = after.strip_prefix('{')
            && let Some(end) = braced.find('}')
            && let Some(value) = lookup(&braced[..end])
        {
            out.push_str(&value);
            rest = &braced[end + 1..];
        } else {
            let len = after
                .find(|c: char| !(c.is_ascii_alphanumeric() || c == '_'))
                .unwrap_or(after.len());
            match lookup(&after[..len]).filter(|_| len > 0) {
                Some(value) => {
                    out.push_str(&value);
                    rest = &after[len..];
                }
                None => {
                    out.push('$');
                    rest = after;
                }
            }
        }
    }
    out.push_str(rest);
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn vars() -> Vec<(String, String)> {
        vec![
            ("AppID".into(), "syncthing".into()),
            ("PUID".into(), "1000".into()),
        ]
    }

    #[test]
    fn substitutes_known_variables_only() {
        let out = substitute(
            "a=$AppID b=${AppID}/x c=$PUIDX d=$$AppID e=${OTHER} f=$ g=${PUID}",
            &vars(),
        );
        assert_eq!(
            out,
            "a=syncthing b=syncthing/x c=$PUIDX d=$$AppID e=${OTHER} f=$ g=1000"
        );
    }

    #[test]
    fn escapes_dollars_in_values() {
        let vars = vec![("TZ".into(), "a$b".into())];
        assert_eq!(substitute("$TZ", &vars), "a$$b");
    }
}
