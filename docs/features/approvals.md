# Approvals and simulation for API tokens

An AI agent or a script that holds an API token with the *read and act* scope can change
LarOS as its owner could. Most changes are everyday ones (start an app, make a folder), but
some are hard to undo or reach beyond the box. For those, LarOS asks the owner first, on the
LarOS screen. A token can also be made more careful: ask before *every* change, or only
pretend (simulation).

## Goal

- An agent can do everyday work on its own, but never removes data, cuts the network or
  restarts the server without the person saying yes at that moment.
- The person can try an agent safely: in simulation it plans and "runs" changes, and LarOS
  answers what would have happened without touching anything.

## Behaviour

### Which changes wait

A change made with a token waits for approval when it is **sensitive**:

- any `DELETE` (uninstall an app, delete for good from the Trash, delete a VM, forget a device...);
- any change under members' app access, automations (they run changes later), power, system (restart LarOS), disks, network, SSH, updates, Cloudflare, dynamic DNS, the UPS, where notifications are sent,
  Tailscale, WireGuard, gateway, certificates, shares, shared folders, share links, file requests, remote mounts, cloud drives,
  backups, settings, migration, Docker space, virtual machines and Store sources;
- saving a text file through the API, changing an app's settings or permissions, rolling
  back an app update, changing its dependencies or backup protection, recovering a previous app version
  with its data, or moving the app to another disk;
- installing an app, adding a custom one or editing an app's compose file: these decide what
  runs on the machine (a compose can ask for `privileged` or mount `/`), and their consent to
  those permissions travels in the request itself, so only the owner may give it.

Reads never wait. Browser sessions never wait: the person is the one clicking.

Per token, the owner can change:

- **Ask before sensitive changes** (on by default): the sensitive changes above wait. The
  owner can turn it off for a token they trust; that token then makes them at once, like
  any other change. Stored as `skip_approval` (off by default, so older tokens and requests
  that leave it out keep asking).
- **Ask before every change**: every change waits, not only the sensitive ones. It wins over
  turning off the sensitive question.
- **Simulation**: no change is made. LarOS answers `200` with
  `{ simulated: true, method, path, body, needsApproval }` and does nothing. Simulation wins
  over asking.

Asking before every change and simulation are off for new tokens, set in the *New token* dialog (for tokens that act) or later by
tapping a token in Settings › Agents & API.

### The flow

1. The token sends the change. LarOS records a redacted preview and a fingerprint of the
   request (method, path with query, body up to 64 KB) and answers `403` with code
   `approval_pending` and param `id`.
   Sending the same request again while it waits returns the same id; no duplicate.
2. The owner sees a prompt over whatever is open ("Claude Desktop asks to: Uninstall jellyfin
   and delete its data", plus the redacted preview) with **Allow**, **Deny** and **Later**, and a
   notification (`agent_approval_requested`). The same requests, with past answers, are listed
   in Settings › Agents & API › Requests.
3. Once allowed, the token repeats the **same** request with header
   `X-Lar-Approval: <id>`. It runs once. The MCP tools that act take an `approval_id` argument
   that becomes this header.

Answers to a repeated request:

| Situation | Answer |
|---|---|
| allowed, same token and identical request | runs (the approval is spent) |
| still waiting | `403 approval_pending` |
| denied | `403 approval_denied` |
| unknown id, another token's, a different request, already used, or too old | `403 approval_invalid` |
| body over 64 KB | `403 approval_body_too_large` (make it on the screen) |
| preview omits what the owner needs to review | `403 approval_not_previewable` |

## Rules and edge cases

- A request waits at most **10 minutes** for an answer, and an allowed one must be repeated
  within 10 minutes of the answer; after that it reads as *expired*.
- An approval fits only the request it was made for: the server compares a SHA-256 of
  the original method, path with query and body bytes. Changing even one hidden byte makes
  a different request. Spending an approval is one atomic update, so two copies sent at once
  cannot both run.
- Only the token's owner sees and answers its requests. The routes live under
  `/api/v1/account/approvals`, which no token can reach, so an agent cannot approve itself.
- Revoking a token deletes its requests.
- The order of layers: session or token → token scope and closed areas → members' limits →
  approvals. So a read-only token is refused before anything is held.

### What the preview keeps

- Credential values in JSON and query parameters appear as `[hidden]`. The preview keeps
  ordinary fields, environment variable names and non-secret labels. JSON nulls and booleans
  in credential fields remain visible. Environment override values are always hidden.
- URLs keep their scheme, host and path. User information, query strings and fragments are
  visibly masked where present. Webhook URLs show their origin and a hidden-path marker.
  The cloud drive OAuth redirect is hidden in full.
- The text editor preview and Compose commands mask individual credentials while showing the
  surrounding text. Compose environment values are hidden while variable names stay visible.
  Images, privileges, mounts, networks and ports must remain visible. Raw uploads and
  wallpaper changes show the byte count. The converter hides pasted `docker run` text because
  conversion itself makes no change. The prompt shows the entire preview in a scroll area.
- LarOS rejects a held request whose preview cannot show what the owner would authorize.
  This includes malformed queries, invalid or excessively nested JSON for sensitive changes
  with structured bodies, unparseable URL fields in sensitive changes, and non-UTF-8 editor
  contents. Compose must use unambiguous YAML with visible runtime settings. Anchors, aliases,
  tags, inline content, configs or secrets, and block scalars or multi-line secret values can
  prevent that. The request is refused before creating or using an approval or notifying the
  owner, even when an old approval ID is supplied. Simulation still returns a masked preview.
  Included or extended Compose files and runtime settings that depend on variable interpolation
  also require making the change on the LarOS screen.
- The migration cleared old request bodies and stripped queries from old request paths and
  approval notifications in SQLite. It enables `secure_delete` for those updates. Old
  fingerprints still work. Earlier WAL frames, database copies and already delivered
  notifications may retain historical data.

## Where it lives

- Domain `approvals`: `HeldAction` (request + digest), `Approval`, `ApprovalStatus`
  (`status_at` applies the time window), port `ApprovalStore`; `ApiTokenOptions` on tokens.
- Application: `HoldAction` (notifies new requests), `UseApproval`, `ListApprovals`,
  `DecideApproval`; `SetApiTokenOptions`.
- Infrastructure: `SqliteApprovalStore`, table `approvals_requests`; columns `simulate`,
  `confirm_all` and `skip_approval` on `api_tokens`.
- API: `approvals::hold_sensitive` layer and `sensitive()` list; routes `GET /`,
  `POST /{id}/approve`, `POST /{id}/deny` under `/api/v1/account/approvals`;
  `PATCH /api/v1/account/api-tokens/{id}` for the options.
- Web: `web/src/shell/common/approvals/` (prompt, polling hook, `describeAction`),
  `web/src/apps/settings/api/RequestsGroup.tsx`, `TokenOptionsDialog.tsx`.
