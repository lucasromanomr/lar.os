# lar-totp

Time-based one-time passwords as described in RFC 6238 (HMAC-SHA1, 6 digits, 30-second
steps), the format every authenticator app (Google Authenticator, 1Password, Aegis,
Microsoft Authenticator...) reads from an `otpauth://` QR code.

- `Secret`: the shared key, created from random bytes and shown as unpadded base32.
- `code_at(secret, step)`: the code for one time step.
- `verify(secret, code, unix_seconds, skew)`: the step a code matches, accepting `skew`
  steps before and after to absorb clock drift. Comparison is constant time.
- `otpauth_uri(secret, issuer, account)`: the text for the QR code.

The crate knows nothing about LarOS: no I/O, no randomness source (the caller passes the
bytes), no storage. Callers keep the last accepted step to refuse a code used twice.
