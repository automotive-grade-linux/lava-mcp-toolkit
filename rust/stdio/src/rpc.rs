// SPDX-License-Identifier: Apache-2.0
// Copyright 2026 lava-toolkit contributors

//! JSON-RPC / MCP method dispatch, independent of the stdio transport loop.

use crate::lava_client::LavaClient;
use crate::tools::{call_tool, tool_list};
use serde_json::{json, Value};

pub const SERVER_NAME: &str = "lava-mcp-stdio";
pub const SERVER_VERSION: &str = "0.1.0";

pub struct RpcError {
    pub code: i64,
    pub message: String,
}

/// Dispatch one already-parsed JSON-RPC request. Returns (result, error).
pub fn handle_rpc(client: &LavaClient, method: &str, params: &Value) -> (Option<Value>, Option<RpcError>) {
    match method {
        "initialize" => (
            Some(json!({
                "protocolVersion": "2024-11-05",
                "capabilities": {"tools": {}},
                "serverInfo": {"name": SERVER_NAME, "version": SERVER_VERSION}
            })),
            None,
        ),
        "tools/list" => (Some(json!({"tools": tool_list()})), None),
        "tools/call" => {
            let name = params.get("name").and_then(|v| v.as_str()).unwrap_or("");
            let empty = json!({});
            let arguments = params.get("arguments").unwrap_or(&empty);
            let (text, is_err) = call_tool(client, name, arguments);
            (
                Some(json!({
                    "content": [{"type": "text", "text": text}],
                    "isError": is_err
                })),
                None,
            )
        }
        "ping" => (Some(json!({})), None),
        other => (
            None,
            Some(RpcError {
                code: -32601,
                message: format!("method not found: {}", other),
            }),
        ),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn initialize_returns_protocol_version() {
        let client = LavaClient::new("https://unused.invalid", "tok");
        let (result, err) = handle_rpc(&client, "initialize", &json!({}));
        assert!(err.is_none());
        assert_eq!(result.unwrap()["protocolVersion"], "2024-11-05");
    }

    #[test]
    fn tools_list_nonempty() {
        let client = LavaClient::new("https://unused.invalid", "tok");
        let (result, err) = handle_rpc(&client, "tools/list", &json!({}));
        assert!(err.is_none());
        assert!(result.unwrap()["tools"].as_array().unwrap().len() > 0);
    }

    #[test]
    fn unknown_method_returns_rpc_error() {
        let client = LavaClient::new("https://unused.invalid", "tok");
        let (result, err) = handle_rpc(&client, "bogus/method", &json!({}));
        assert!(result.is_none());
        assert_eq!(err.unwrap().code, -32601);
    }

    #[test]
    fn tools_call_routes_to_call_tool() {
        let client = LavaClient::new("https://unused.invalid", "tok");
        let (result, err) = handle_rpc(
            &client,
            "tools/call",
            &json!({"name": "lava_get_job", "arguments": {}}),
        );
        assert!(err.is_none());
        let r = result.unwrap();
        assert_eq!(r["isError"], true); // missing job_id
    }
}
