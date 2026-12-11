#![allow(clippy::unwrap_used)]

use serde_json::json;

use super::*;

struct Echo;

impl ToolHost for Echo {
    fn tools(&self) -> Vec<Tool> {
        vec![Tool::new(
            "echo",
            "Echo",
            "Says it back.",
            json!({ "type": "object" }),
            true,
            false,
        )]
    }
    async fn call(&self, _: &str, arguments: Value) -> ToolResult {
        if arguments.get("fail").is_some() {
            return ToolResult::error("asked to fail");
        }
        ToolResult::json(json!({ "said": arguments["text"] }))
    }
}

const INFO: ServerInfo = ServerInfo {
    name: "test",
    title: "Test",
    version: "1.0.0",
    instructions: "Be kind.",
};

async fn send(message: Value) -> Option<Value> {
    handle(&message, &Echo, &INFO).await
}

#[tokio::test]
async fn initialize_agrees_on_a_version() {
    let reply = send(json!({ "jsonrpc": "2.0", "id": 1, "method": "initialize",
        "params": { "protocolVersion": "2025-06-18", "capabilities": {}, "clientInfo": { "name": "c", "version": "1" } } }))
    .await
    .unwrap();
    assert_eq!(reply["result"]["protocolVersion"], "2025-06-18");
    assert_eq!(reply["result"]["serverInfo"]["name"], "test");
    assert!(reply["result"]["capabilities"]["tools"].is_object());
    let newer = send(json!({ "jsonrpc": "2.0", "id": 2, "method": "initialize", "params": { "protocolVersion": "2099-01-01" } }))
        .await
        .unwrap();
    assert_eq!(newer["result"]["protocolVersion"], PROTOCOL_VERSIONS[0]);
}

#[tokio::test]
async fn notifications_get_no_reply() {
    assert!(
        send(json!({ "jsonrpc": "2.0", "method": "notifications/initialized" }))
            .await
            .is_none()
    );
}

#[tokio::test]
async fn lists_and_calls_tools() {
    let list = send(json!({ "jsonrpc": "2.0", "id": "a", "method": "tools/list" }))
        .await
        .unwrap();
    assert_eq!(list["result"]["tools"][0]["name"], "echo");
    assert_eq!(list["result"]["tools"][0]["inputSchema"]["type"], "object");
    assert_eq!(list["result"]["tools"][0]["annotations"]["readOnlyHint"], true);
    let call = send(json!({ "jsonrpc": "2.0", "id": 3, "method": "tools/call", "params": { "name": "echo", "arguments": { "text": "hi" } } }))
        .await
        .unwrap();
    assert_eq!(call["id"], 3);
    assert_eq!(call["result"]["structuredContent"]["said"], "hi");
    assert_eq!(call["result"]["isError"], false);
    let failed = send(json!({ "jsonrpc": "2.0", "id": 4, "method": "tools/call", "params": { "name": "echo", "arguments": { "fail": 1 } } }))
        .await
        .unwrap();
    assert_eq!(failed["result"]["isError"], true);
    assert_eq!(failed["result"]["content"][0]["text"], "asked to fail");
}

#[tokio::test]
async fn protocol_mistakes_are_json_rpc_errors() {
    let unknown_tool =
        send(json!({ "jsonrpc": "2.0", "id": 5, "method": "tools/call", "params": { "name": "nope" } }))
            .await
            .unwrap();
    assert_eq!(unknown_tool["error"]["code"], INVALID_PARAMS);
    let unknown_method = send(json!({ "jsonrpc": "2.0", "id": 6, "method": "resources/list" }))
        .await
        .unwrap();
    assert_eq!(unknown_method["error"]["code"], METHOD_NOT_FOUND);
    let not_rpc = send(json!({ "id": 7, "method": "ping" })).await.unwrap();
    assert_eq!(not_rpc["error"]["code"], INVALID_REQUEST);
    let ping = send(json!({ "jsonrpc": "2.0", "id": 8, "method": "ping" }))
        .await
        .unwrap();
    assert_eq!(ping["result"], json!({}));
}
