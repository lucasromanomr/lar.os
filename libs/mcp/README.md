# lar-mcp

Server-side JSON-RPC dispatch for the [Model Context Protocol](https://modelcontextprotocol.io/).
The library implements the tool protocol. A host supplies tools, permissions,
and a transport. For setup, tool capabilities, and scopes, see the
[LarOS MCP guide](../../docs/features/mcp.md).
[Project website](https://lucasromanomr.github.io/lar.os/)

| API | Responsibility |
| --- | --- |
| `handle(message, host, info).await` | Dispatch one parsed JSON-RPC message and return the reply. Notifications yield `None`. |
| `ToolHost` | List tools and implement `call(name, arguments)`. |
| `Tool` | Describe a tool, its JSON Schema argument contract, and annotations. |
| `ToolResult` | Return a successful tool result or mark a tool failure with `isError: true`. |

The dispatcher handles `initialize`, `ping`, `tools/list`, and `tools/call`.
Unsupported request methods return JSON-RPC error `-32601`. Tool failures
appear in the result so clients can present them to the model.

LarOS serves `POST /api/v1/mcp` with JSON responses. The HTTP integration
checks [API tokens](../../docs/features/api-tokens.md) and applies the
operation's permissions. See the [API integration](../../crates/api/src/mcp/)
and the [library entry point](src/lib.rs).

Run `cargo test -p lar-mcp` from the repository root.
