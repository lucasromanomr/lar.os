/// Longest log line kept (and shown as an error message).
const MAX_LINE: usize = 300;

/// Markers of secrets in rclone output: JSON keys and config lines of the
/// token, Google access tokens (`ya29.`), refresh tokens (`1//`) and client
/// secrets (`GOCSPX-`).
const SECRET_MARKERS: [&str; 7] = [
    "access_token",
    "refresh_token",
    "client_secret",
    "token =",
    "ya29.",
    "1//",
    "GOCSPX",
];

/// A line of rclone's output made safe for the log and the status: control
/// characters dropped, capped at 300 characters, and every word that looks
/// like (or follows) a token or client secret replaced by `[redacted]`.
pub fn scrub_line(line: &str) -> String {
    let lower = line.to_ascii_lowercase();
    if lower.contains("token =") || lower.contains("token=") {
        // A config line or a dump of one: keep nothing after the key.
        let at = lower.find("token").unwrap_or(0);
        return cap(&format!("{}[redacted]", &line[..at]));
    }
    let words: Vec<String> = line
        .split_whitespace()
        .map(|w| {
            if SECRET_MARKERS
                .iter()
                .any(|m| w.contains(m) || w.to_ascii_lowercase().contains(m))
            {
                "[redacted]".to_owned()
            } else {
                w.to_owned()
            }
        })
        .collect();
    cap(&words.join(" "))
}

fn cap(s: &str) -> String {
    s.chars().filter(|c| !c.is_control()).take(MAX_LINE).collect()
}

/// Why rclone stopped, from its last (already scrubbed) output lines: the
/// text of the last `ERROR`/`CRITICAL` line without its timestamp, else the
/// last line, else a generic message.
pub fn exit_reason(lines: &[String]) -> String {
    let message = |l: &str| {
        for level in ["CRITICAL:", "ERROR :", "ERROR:", "Fatal error:"] {
            if let Some(at) = l.find(level) {
                return l[at + level.len()..].trim().to_owned();
            }
        }
        l.trim().to_owned()
    };
    lines
        .iter()
        .rev()
        .find(|l| l.contains("ERROR") || l.contains("CRITICAL") || l.contains("Fatal error"))
        .or_else(|| lines.iter().rev().find(|l| !l.trim().is_empty()))
        .map(|l| message(l))
        .filter(|m| !m.is_empty())
        .unwrap_or_else(|| "rclone stopped".to_owned())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hides_tokens_and_secrets() {
        for line in [
            r#"2026/12/10 DEBUG : token = {"access_token":"ya29.abc","refresh_token":"1//0g"}"#,
            r#"{"access_token": "ya29.abc", "refresh_token": "1//0gxyz"}"#,
            "Using client_secret GOCSPX-abc",
            "Authorization: Bearer ya29.a0AfB",
        ] {
            let out = scrub_line(line);
            for secret in ["ya29", "1//0g", "GOCSPX"] {
                assert!(!out.contains(secret), "{line} -> {out}");
            }
        }
        assert_eq!(
            scrub_line("2026/12/10 NOTICE: Serving remote control"),
            "2026/12/10 NOTICE: Serving remote control"
        );
    }

    #[test]
    fn caps_and_strips_control_characters() {
        assert_eq!(scrub_line(&"x".repeat(1000)).len(), MAX_LINE);
        assert_eq!(scrub_line("a\u{1b}[31mb"), "a[31mb");
    }

    #[test]
    fn picks_the_last_error() {
        let lines = vec![
            "2026/12/10 21:00:00 NOTICE: Config file not found".to_owned(),
            "2026/12/10 21:00:01 ERROR : drive: couldn't fetch token: invalid_grant".to_owned(),
            "2026/12/10 21:00:01 NOTICE: exiting".to_owned(),
        ];
        assert_eq!(exit_reason(&lines), "drive: couldn't fetch token: invalid_grant");
        assert_eq!(
            exit_reason(&["2026/12/10 CRITICAL: Fatal error: daemon exited".to_owned()]),
            "Fatal error: daemon exited"
        );
        assert_eq!(
            exit_reason(&["fusermount3: not found".to_owned()]),
            "fusermount3: not found"
        );
        assert_eq!(exit_reason(&[]), "rclone stopped");
    }
}
