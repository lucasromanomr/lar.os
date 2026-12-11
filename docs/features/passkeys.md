# Passkeys

Plan item 5d (account security). Builds on [account.md](account.md) and
[two-factor.md](two-factor.md).

## Goal
Sign in with Face ID, a fingerprint or the device PIN instead of typing a password. A passkey
is a key pair made by the phone, computer or password manager (iCloud Keychain, Google
Password Manager, 1Password, Bitwarden, Windows Hello, a security key); the server keeps only
the public half.

## The name rule (relying party ID)
A passkey is bound to the host name in the address bar. LarOS is reached by several names
(`lar.local`, the Tailscale `*.ts.net` name, the owner's domain through Cloudflare, an IP),
and a passkey made on one does not work on another. Browsers also refuse passkeys:
- on a bare IP address (`passkeys_need_name`);
- over plain HTTP, except `localhost` (`passkeys_need_https`).

So the server takes the relying party from the request's `Origin` header (which must match
`Host`), stores it with each passkey, and only accepts a passkey on its own name. The Account
dialog says which name the page is on and marks passkeys made on another one. The password
(plus the two-factor code, when on) always remains as a way in.

## Behaviour
### Adding (Settings › Account › Sign-in and security › Passkeys)
1. `POST /api/v1/account/passkeys/register/options` answers a 32-byte challenge, the relying
   party ID, the user handle (user id as 8 bytes), the user's passkeys on this name (so a
   device is not added twice) and the algorithms (ES256, EdDSA, RS256).
2. The page calls `navigator.credentials.create()` asking for a discoverable credential,
   required user verification and attestation `none`.
3. `POST /api/v1/account/passkeys/register` checks the answer and stores the credential id,
   COSE public key, counter, name and a label from the browser ("Safari on iPhone").

### Signing in
1. `POST /api/v1/auth/passkey/options`: a challenge for this name; no user yet.
2. The sign-in screen's *Sign in with a passkey* calls `navigator.credentials.get()`; the
   device offers its passkeys for this name.
3. `POST /api/v1/auth/passkey` finds the credential, checks the signature with the stored key
   and opens the session. A passkey proves the device and the user (biometrics or PIN), so no
   password or two-factor code is asked. A closed passkey sheet is not shown as an error.

### Checks
- `clientDataJSON`: ceremony type, the issued challenge, exact origin, not cross-origin.
- `authenticatorData`: SHA-256 of the relying party ID, user present and user verified flags.
- Registration: format `none` only; the key must be ES256 (P-256), EdDSA (Ed25519) or RS256.
- Sign-in: signature over `authenticatorData || SHA-256(clientDataJSON)`; the user handle, when
  sent, must be the owner's; a counting authenticator must count up (else it may be cloned).
- Each challenge lasts five minutes and works once (kept in memory).

### Removing
Each passkey has a remove button. The device keeps its copy, but it no longer signs in here.

## Storage
`passkeys_credentials`: user, credential id (unique), COSE public key, counter, relying party
ID, label, synced flag, created and last used times; removed with the user.

## Code
`libs/webauthn` (`lar-webauthn`) does the parsing and cryptography with `ring` and its own
small CBOR reader (no OpenSSL, so the cross-compiled release stays simple). The `passkeys`
feature wraps it behind the `PasskeyVerifier` port.
