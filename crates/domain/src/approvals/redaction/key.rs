//! Identifies credential fields and names without matching arbitrary substrings.

pub(super) fn secret(name: &str) -> bool {
    let mut words = name
        .split(|c: char| !c.is_ascii_alphanumeric())
        .flat_map(words)
        .map(str::to_ascii_lowercase)
        .peekable();
    while let Some(word) = words.next() {
        let next = words.peek().map(String::as_str);
        if secret_word(&word)
            || (word == "token" && next != Some("id"))
            || (key_qualifier(&word) && next == Some("key"))
            || (word == "recovery" && next == Some("code"))
            || (word == "redirect" && next == Some("url"))
        {
            return true;
        }
    }
    false
}

fn secret_word(word: &str) -> bool {
    matches!(
        word,
        "password"
            | "passwords"
            | "passwd"
            | "pwd"
            | "pass"
            | "passcode"
            | "passphrase"
            | "psk"
            | "pin"
            | "secret"
            | "secrets"
            | "tokens"
            | "credential"
            | "credentials"
            | "otp"
            | "authorization"
            | "bearer"
            | "jwt"
            | "cookie"
            | "webhook"
            | "command"
            | "newpassword"
            | "currentpassword"
            | "clientsecret"
            | "bottoken"
            | "privatekey"
            | "presharedkey"
            | "authkey"
            | "apikey"
            | "accesskey"
            | "secretkey"
            | "recoverycode"
            | "redirecturl"
            | "accesstoken"
            | "refreshtoken"
            | "apitoken"
            | "sessiontoken"
    )
}

fn key_qualifier(word: &str) -> bool {
    matches!(
        word,
        "api"
            | "auth"
            | "private"
            | "preshared"
            | "shared"
            | "access"
            | "signing"
            | "encryption"
            | "session"
            | "client"
    )
}

/// Boundaries in camelCase, PascalCase and acronyms such as SMTPPassword.
fn words(mut part: &str) -> impl Iterator<Item = &str> {
    let folded = part.to_ascii_lowercase();
    let whole_word = secret_word(&folded)
        || key_qualifier(&folded)
        || matches!(
            folded.as_str(),
            "token" | "tokenid" | "id" | "key" | "recovery" | "code" | "redirect" | "url"
        );
    std::iter::from_fn(move || {
        if part.is_empty() {
            return None;
        }
        let bytes = part.as_bytes();
        let end = if whole_word {
            bytes.len()
        } else {
            (1..bytes.len())
                .find(|&i| {
                    bytes[i].is_ascii_uppercase()
                        && (!bytes[i - 1].is_ascii_uppercase()
                            || bytes.get(i + 1).is_some_and(u8::is_ascii_lowercase))
                })
                .unwrap_or(bytes.len())
        };
        let (word, rest) = part.split_at(end);
        part = rest;
        Some(word)
    })
}

/// Fields that identify what an operation uses or what access it will receive.
pub(super) fn decision(name: &str) -> bool {
    matches!(
        name,
        "image"
            | "privileged"
            | "network_mode"
            | "networkMode"
            | "hostNetwork"
            | "hostProcesses"
            | "pid"
            | "cap_add"
            | "capabilities"
            | "devices"
            | "volumes"
            | "ports"
            | "source"
            | "target"
            | "destination"
            | "folder"
            | "name"
            | "id"
            | "path"
            | "host"
            | "container"
            | "systemPaths"
            | "sharedFolders"
    ) || ["Path", "Id", "_path", "_id"]
        .iter()
        .any(|suffix| name.ends_with(suffix))
}
