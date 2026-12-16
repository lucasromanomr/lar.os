# lar-webauthn

Verify browser WebAuthn responses for passkey registration and sign-in.
LarOS uses this library to check the challenge, browser origin, relying
party, and authenticator response. [LarOS passkey guide](../../docs/features/passkeys.md) · [Project website](https://lucasromanomr.github.io/lar.os/)

| API | Purpose |
| --- | --- |
| `RelyingParty` | Holds the relying party's host name and exact browser origin. |
| `verify_registration` | Verify a `navigator.credentials.create()` response and return the credential ID, COSE public key, signature counter, and backup state. |
| `verify_assertion` | Verify a `navigator.credentials.get()` response with its stored key and counter, then return the new counter. |

The library requires user verification, supports ES256, EdDSA, and RS256
keys, and accepts registration with `none` attestation. The caller issues
and consumes challenges, associates credentials with accounts, and stores
the public key and updated signature counter. Verification performs no I/O.

Run `cargo test -p lar-webauthn` from the repository root. See the
[library entry point](src/lib.rs) and the [WebAuthn specification](https://www.w3.org/TR/webauthn-3/).
