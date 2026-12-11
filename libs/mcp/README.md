# lar-mcp

The server side of the [Model Context Protocol](https://modelcontextprotocol.io) for tools,
with no knowledge of LarOS or of HTTP.

- `handle(message, host, info)` takes one JSON-RPC message (already parsed) and answers the
  JSON-RPC reply, or `None` for a notification.
- Methods: `initialize` (protocol version negotiation), `ping`, `tools/list`, `tools/call`.
  Everything else is `-32601 method not found`; notifications are accepted and ignored.
- The caller implements `ToolHost`: the list of `Tool`s (name, description, JSON Schema of the
  arguments, hints) and `call(name, arguments)`, which answers a `ToolResult`.
- Tool failures are results with `isError: true` (the model sees them); protocol errors are
  JSON-RPC errors.

Transport (Streamable HTTP, `stdio`) is up to the caller. LarOS serves it over HTTP `POST` with
JSON replies only (`crates/api/src/mcp`).

Tests: `cargo test -p lar-mcp`.
