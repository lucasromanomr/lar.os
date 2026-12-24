# Two-factor authentication

Plan item 5d (account security). Builds on [account.md](account.md) and [users.md](users.md).

## Goal
After the password, sign-in can ask for a six-digit code from an authenticator app on the
user's phone (1Password, Google Authenticator, Microsoft Authenticator, Aegis, Bitwarden...).
A stolen password alone then no longer opens the server. Every user, members included,
turns it on for their own account; nobody can force it on someone else.

## Behaviour
### Turning it on (Settings › Account › Sign-in and security)
1. The user types the current password. The server makes a random 160-bit key and keeps it as
   *pending*: sign-in does not change yet.
2. The page shows the key as a QR code (`otpauth://totp/LarOS:<user>?secret=...`) and as text in
   groups of four for typing by hand.
3. The user types the first code the app shows. If it matches, two-factor is on and the server
   answers ten recovery codes (`xxxxx-xxxxx`, no look-alike letters). They are shown once, with
   *Copy* and *Save as file*; only their SHA-256 is stored.

Starting again before step 3 replaces the pending key. An enabled key is never replaced by a
pending one: the user turns it off first.

### Signing in
`POST /api/v1/auth/login` with the right password answers, for these users, a `challenge`
instead of the session cookie. The sign-in screen then asks for a code and sends it with the
challenge to `POST /api/v1/auth/two-factor`, which sets the cookie.

- Six digits are checked as a TOTP code (RFC 6238: HMAC-SHA1, 30-second steps), accepting one
  step before and after for clock drift. Each step works once: the last accepted step is stored
  and an equal or older one is refused, so a code seen over a shoulder cannot be replayed.
- Anything else is checked as a recovery code; case, spaces and dashes don't matter. A recovery
  code works once.
- A challenge lasts five minutes and five tries; then the password has to be typed again
  (`two_factor_challenge_expired`). Challenges live in memory, so a restart only means typing the
  password again. The per-address limit on wrong passwords still applies before any challenge.
- Wrong codes also add up per user across challenges: after ten within 15 minutes every code is refused (429 `rate_limited`) until the 15 minutes pass, since each right password hands out a fresh challenge. A right code clears the count.
- The app gate login page (`/.lar/login` on gated app hostnames of the local network) shows the same code step.

### Managing it
With two-factor on, the row opens a dialog that shows how many recovery codes are left and,
after the password, makes ten new ones (the old ones stop working) or turns two-factor off.

### Lost phone
- The user signs in with a recovery code, then turns two-factor off and on again with the new
  phone.
- Without recovery codes, an administrator opens Settings › Users, picks the person and
  *Turn off two-factor…*. Administrators can't do this to themselves: their way back is a
  recovery code, or another administrator.

## API
| Route | Who | What |
|---|---|---|
| `GET /api/v1/account/two-factor` | anyone signed in | `{ enabled, recoveryCodesLeft }` |
| `POST /api/v1/account/two-factor/setup` `{ password }` | anyone | `{ secret, uri }` of a pending key |
| `POST /api/v1/account/two-factor/confirm` `{ code }` | anyone | `{ recoveryCodes }`, turns it on |
| `POST /api/v1/account/two-factor/recovery-codes` `{ password }` | anyone | new `{ recoveryCodes }` |
| `POST /api/v1/account/two-factor/off` `{ password }` | anyone | `204` |
| `GET /api/v1/two-factor/users` | administrators | `{ userIds }` with two-factor on |
| `DELETE /api/v1/two-factor/users/{id}` | administrators | `204`, turns it off for that user |
| `POST /api/v1/auth/two-factor` `{ challenge, code }` | no session | the user, plus the session cookie |

Error codes: `account_wrong_password`, `two_factor_wrong_code`, `two_factor_already_on`,
`two_factor_not_started`, `two_factor_off`, `two_factor_reset_own`, `two_factor_challenge_expired`.

## Storage
- `two_factor_totp`: `user_id`, the key in base32, `enabled_at` (NULL while pending) and
  `last_step`. The key has to be readable to check codes; the database is only readable by root
  on the server, like the rest of LarOS's state.
- `two_factor_recovery_codes`: SHA-256 of each normalised code and when it was used.
- Both go with the user (`ON DELETE CASCADE`).

## Code
`libs/totp` (`lar-totp`) computes and checks codes and builds the URI; the `two_factor` feature
wraps it behind the `OneTimeCodes` port. `Login` gets a `SecondFactorGate` that hands out
challenges; `FinishSignIn` checks the code and opens the session.

## Next
Passkeys (WebAuthn) sign in without password or code: see [passkeys.md](passkeys.md).
