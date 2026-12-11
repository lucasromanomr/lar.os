//! The `otpauth://` URI that authenticator apps read from a QR code.

use crate::{DIGITS, STEP_SECONDS, Secret};

/// `otpauth://totp/<issuer>:<account>?secret=..&issuer=..&algorithm=SHA1&digits=6&period=30`.
///
/// Issuer and account are percent-encoded, so spaces and `:` in them are safe.
#[must_use]
pub fn otpauth_uri(secret: &Secret, issuer: &str, account: &str) -> String {
    let issuer = encode(issuer);
    format!(
        "otpauth://totp/{issuer}:{account}?secret={secret}&issuer={issuer}&algorithm=SHA1&digits={DIGITS}&period={STEP_SECONDS}",
        account = encode(account),
        secret = secret.to_base32(),
    )
}

/// Percent-encodes everything but RFC 3986 unreserved characters.
fn encode(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for byte in text.bytes() {
        if byte.is_ascii_alphanumeric() || b"-._~".contains(&byte) {
            out.push(char::from(byte));
        } else {
            out.push_str(&format!("%{byte:02X}"));
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn builds_the_uri_with_encoded_labels() {
        let secret = Secret::from_bytes(b"12345678901234567890".to_vec()).unwrap();
        let uri = otpauth_uri(&secret, "LarOS casa", "lucas");
        assert_eq!(
            uri,
            "otpauth://totp/LarOS%20casa:lucas?secret=GEZDGNBVGY3TQOJQGEZDGNBVGY3TQOJQ&issuer=LarOS%20casa&algorithm=SHA1&digits=6&period=30"
        );
    }
}
