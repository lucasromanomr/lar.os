# API tokens

Personal tokens let something that is not a browser use LarOS as one of its people: an AI
agent through MCP (see `mcp.md` once it lands), a shell script, Home Assistant, n8n. They are
the base of D11 in `docs/benchmark.md`.

## Goal

Give each agent or integration its own credential, so the person can see what each one is,
limit what it can do, let it expire, and cut it off without touching their password or
their other devices.

## Behaviour

- **Where**: Settings › Agents & API, for every account (members too). The page lists the
  account's own tokens, newest first, with name, access, expiry, last use and the last four
  characters of the secret, and a *Revoke* button behind a confirmation.
- **Making one**: a name (1–60 characters, the "who uses it"), the access and how long it
  lasts (7, 30 or 90 days, a year, or until revoked; the API takes 1–365 days or `null`).
  The secret (`lar_` + 43 base64url characters, 32 random bytes) is shown once, with a copy
  button and an example `curl` call. LarOS keeps only its SHA-256; nobody can read it again.
- **Using one**: `Authorization: Bearer lar_…` on any `/api/v1` request. The token acts as its
  owner with the owner's *current* role: a member's token reaches only what members reach,
  and changing someone's role changes their tokens at once.
- **Access**:
  - *Read only*: `GET` and `HEAD` only; anything else answers 403 `api_token_read_only`.
  - *Read and act*: whatever the owner could do in the browser, except the closed areas.
- **Closed areas** (403 `api_token_area_closed` for every token): `/api/v1/account/**`
  (profile, password, sessions, two-factor, passkeys and the tokens themselves),
  `/api/v1/users/**`, `/api/v1/two-factor/**`, `/api/v1/terminal/**`,
  `/api/v1/factory-reset/**`, `/api/v1/settings-transfer/**` (its export holds every password
  hash and key, its import replaces every account) and the VM console
  (`/api/v1/vms/{name}/console`, a GET that types into the machine). A token can therefore
  never mint itself a wider or longer-lived token, lock its owner out, read every secret, open
  a root shell or wipe the machine.
- **Ending**: a revoked token stops working on the next request; an expired one answers 401 like
  an unknown one and stays in the list, marked expired, until revoked. Deleting an account
  deletes its tokens. Changing the password does not revoke tokens (they are not sessions);
  the page says to revoke them by hand.
- **Limits**: 50 tokens per account (409 `api_tokens_limit`). Last use is written at most once a
  minute per token, so a chatty agent does not wear the SD card.

## Rules and edge cases

- A malformed bearer, a bearer that is not a LarOS token, or a revoked one is refused with 401
  even if the request also carries a valid session cookie: the caller meant to use the token.
- Tokens do not go through the session list or its activity tracking; they have their own
  *last used*.
- Trial mode (`LAR_TRIAL`) still applies to token requests.
- A token's sensitive changes wait for its owner's approval, and a token can be set to ask
  before every change or to only simulate: see `approvals.md`.
- Errors use the usual body; the codes above have `errors.*` strings in `en` and `pt-BR`.

## Where it lives

- Domain `api_tokens`: `ApiTokenSecret` (text form, hint, digest), `ApiTokenScope`,
  `ApiTokenName`, `ApiTokenLifetime`, port `ApiTokenStore`.
- Application: `CreateApiToken`, `ListApiTokens`, `RevokeApiToken`, `AuthenticateApiToken`.
- Infrastructure: `SqliteApiTokenStore`, table `api_tokens`.
- API: routes under `/api/v1/account/api-tokens`; `accept_tokens` (outside `protect`) turns a
  bearer into the request's `User` + `ApiTokenGrant`; `limit_tokens` (inside) applies the scope
  and closed areas (`token_may`).
- Web: `web/src/apps/settings/api/`.
