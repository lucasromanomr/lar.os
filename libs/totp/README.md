# lar-totp

Generate and verify time-based one-time passwords for authenticator apps.
The library implements [RFC 6238](https://www.rfc-editor.org/rfc/rfc6238) with
HMAC-SHA-1, six digits, and 30-second steps. See
[two-factor authentication in LarOS](../../docs/features/two-factor.md).
[Project website](https://lucasromanomr.github.io/lar.os/)

| API | Purpose |
| --- | --- |
| `Secret::from_bytes` and `Secret::from_base32` | Load a shared key with at least 16 bytes. `to_base32` produces unpadded text for enrollment. |
| `step_at` and `code_at` | Map a Unix timestamp to a time step and generate its code. |
| `verify` | Compare a code in constant time and return the matching step within the caller's clock-skew window. |
| `otpauth_uri` | Create the URI to encode in an enrollment QR code. |

The caller generates a fresh random secret, supplies the time, keeps keys
private, and records the last accepted step to reject replayed codes.
The library performs no I/O, storage, or QR rendering.

Run `cargo test -p lar-totp` from the repository root. See the
[library entry point](src/lib.rs) for signatures and error types.
