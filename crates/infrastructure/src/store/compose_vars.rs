//! Replacing Compose-style variables (`$NAME`, `${NAME}`, `${NAME:-default}`)
//! in catalog files written for other systems. `$$` is a literal `$` and stays.

/// Passes every variable of `s` to `fill(name, whole, has_default)`, where
/// `whole` is the variable as written, and puts what it returns in its place.
/// An error from `fill` (a variable LarOS cannot give) ends the rewrite.
pub(crate) fn replace(
    s: &str,
    mut fill: impl FnMut(&str, &str, bool) -> Result<String, String>,
) -> Result<String, String> {
    let mut out = String::with_capacity(s.len());
    let mut rest = s;
    while let Some(at) = rest.find('$') {
        out.push_str(&rest[..at]);
        let after = &rest[at + 1..];
        if let Some(tail) = after.strip_prefix('$') {
            out.push_str("$$");
            rest = tail;
            continue;
        }
        let (name, has_default, len) = variable(after);
        if name.is_empty() {
            out.push('$');
            rest = after;
            continue;
        }
        out.push_str(&fill(name, &rest[at..at + 1 + len], has_default)?);
        rest = &after[len..];
    }
    out.push_str(rest);
    Ok(out)
}

/// The variable at the start of `after` (just past a `$`): its name, whether
/// it has a default (`${X:-y}`), and how many bytes it takes.
fn variable(after: &str) -> (&str, bool, usize) {
    let name_len = |s: &str| {
        s.find(|c: char| !(c.is_ascii_alphanumeric() || c == '_'))
            .unwrap_or(s.len())
    };
    if let Some(braced) = after.strip_prefix('{') {
        let Some(end) = braced.find('}') else {
            return ("", false, 0);
        };
        let body = &braced[..end];
        let name = &body[..name_len(body)];
        let has_default = body[name.len()..].starts_with([':', '-', '+', '?']);
        return (name, has_default, end + 2);
    }
    let n = name_len(after);
    (&after[..n], false, n)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn show(s: &str) -> String {
        replace(s, |name, whole, has_default| {
            Ok(match name {
                "A" => "1".into(),
                "BAD" => return Err("bad".into()),
                _ => format!("[{whole}|{has_default}]"),
            })
        })
        .unwrap_or_else(|e| e)
    }

    #[test]
    fn replaces_each_form() {
        assert_eq!(show("$A-${A}/x"), "1-1/x");
        assert_eq!(show("${B:-z} $C $$A $ ${"), "[${B:-z}|true] [$C|false] $$A $ ${");
        assert_eq!(show("ok ${BAD}"), "bad");
    }
}
