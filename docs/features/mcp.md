# MCP server

LarOS speaks the [Model Context Protocol](https://modelcontextprotocol.io), so an AI agent
(Claude Desktop, Claude Code, any MCP client) can look at the server and run it the way its
person could. Part of D11 in `docs/benchmark.md`; credentials are the personal API tokens of
`api-tokens.md`.

## Goal

Let a person say "why is Jellyfin slow?" or "free some space and restart Immich" to their
agent, and have it read the real state of the server and act, without giving it the password
and without opening anything the token was not meant to reach.

## Behaviour

- **Endpoint**: `POST /api/v1/mcp`, Streamable HTTP with JSON answers only (no SSE stream, no
  MCP session id). `GET` and `DELETE` answer 405. Protocol versions `2025-11-25`,
  `2025-06-18` and `2025-03-26`; an unknown version gets the newest.
- **Signing in**: the same as the REST API: `Authorization: Bearer lar_…` (recommended, one
  token per agent) or the browser session cookie. No credentials → 401 before any MCP message
  is read.
- **Connecting**: for example
  `claude mcp add --transport http laros https://<server>/api/v1/mcp --header "Authorization: Bearer lar_…"`.
- **Tools**: each tool is exactly one REST call, made through the same signed-in router with the
  caller's own `Authorization`/`Cookie` headers. So the agent can never do more than its token
  could with `curl`: a read-only token's acting tools come back as errors, a member's token sees
  only what members see, trial mode still refuses machine-wide changes.
  - Read: `get_system_summary`, `get_system_metrics`, `list_processes`, `list_apps`,
    `get_app_logs` (1–1000 lines, default 200), `get_app_stats`, `list_app_updates`,
    `list_app_jobs`, `search_store`, `get_store_app`, `list_files`, `search_files`, `list_disks`,
    `get_network_status`.
  - Act: `control_app` (start/stop/restart), `install_app` (Store defaults; apps that ask for
    host-level permissions are refused and must be installed by the person), `update_app`
    (rolls back by itself on failure), `uninstall_app` (data kept unless `delete_data`),
    `create_folder`, `move_to_trash` (restorable).
  - Hints: read tools say `readOnlyHint`; `uninstall_app` says `destructiveHint`, so clients
    ask the person first.
- **Answers**: the API's JSON as `structuredContent` (lists wrapped as `{ "result": [...] }`) and
  as text. A refusal is a tool result with `isError: true` and the text
  `LarOS refused (<status> <code>): <message>`, so the model can explain it or ask for another
  token. Answers over 512 KB are refused with advice to narrow the request.
- **Instructions** sent at `initialize` tell the model that tools act as the person, that read
  tools change nothing, to ask before stopping or removing anything, and how paths work.

## Rules and edge cases

- A request with an `Origin` header that does not name this host is refused (403): a web page on
  another site must not drive the server through a browser (DNS rebinding).
- JSON-RPC batches are refused (`-32600`); the current protocol has none.
- Unknown tools and non-object arguments are protocol errors (`-32602`); missing or wrong
  arguments are tool errors the model can fix.
- The endpoint itself is reachable by every signed-in account and every token scope; the rules
  apply to the forwarded calls, not to the endpoint.

## Approvals

Sensitive changes wait for the owner (see `approvals.md`). The tool answers an error with
`approval_pending` and the id; every acting tool takes an optional `approval_id`, sent as the
`X-Lar-Approval` header when the agent repeats the call after the person allowed it. The server
instructions tell the model to do exactly that.

## Where it lives

- `libs/mcp` (`lar-mcp`): protocol only (JSON-RPC, `initialize`, `ping`, `tools/list`,
  `tools/call`), `ToolHost` trait.
- `crates/api/src/mcp/`: the endpoint, the tool catalog (`read_tools.rs`, `act_tools.rs`),
  argument helpers and the forwarder.

## Next

- Tokens limited to some apps or folders.
