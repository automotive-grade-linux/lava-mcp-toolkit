// SPDX-License-Identifier: Apache-2.0
// Copyright 2026 lava-toolkit contributors

//! Multi-user JSON-RPC / MCP method dispatch.

use crate::lava_client::LavaClient;
use crate::prompts::{get_prompt, prompt_list, INSTRUCTIONS};
use crate::tools::{call_tool, tool_list};
use crate::users::UserMapping;
use serde_json::{json, Value};

pub const SERVER_NAME: &str = "lava-mcp-server";
pub const SERVER_VERSION: &str = "0.1.0";

pub struct RpcError {
    pub code: i64,
    pub message: String,
}

fn whoami_tool() -> Value {
    json!({
        "name": "lava_whoami",
        "description": "Return the LAVA identity (name and instance URL, never the token) that this caller's MCP token is mapped to.",
        "inputSchema": {"type": "object", "properties": {}},
        "annotations": {"readOnlyHint": true, "destructiveHint": false, "idempotentHint": true}
    })
}

pub fn server_tool_list() -> Value {
    let mut tools = vec![whoami_tool()];
    if let Value::Array(rest) = tool_list() {
        tools.extend(rest);
    }
    Value::Array(tools)
}

/// Adds the identity-aware lava_whoami tool on top of the shared dispatch.
pub fn call_tool_as_user(u: &UserMapping, name: &str, args: &Value) -> (String, bool) {
    if name == "lava_whoami" {
        let payload = json!({"mcp_name": u.name, "lava_url": u.lava_url});
        return (payload.to_string(), false);
    }
    let client = LavaClient::new(&u.lava_url, &u.lava_token);
    call_tool(&client, name, args)
}

pub fn handle_rpc(u: &UserMapping, method: &str, params: &Value) -> (Option<Value>, Option<RpcError>) {
    match method {
        "initialize" => (
            Some(json!({
                "protocolVersion": "2024-11-05",
                "capabilities": {"tools": {}, "prompts": {}},
                "instructions": INSTRUCTIONS,
                "serverInfo": {"name": SERVER_NAME, "version": SERVER_VERSION}
            })),
            None,
        ),
        "tools/list" => (Some(json!({"tools": server_tool_list()})), None),
        "tools/call" => {
            let name = params.get("name").and_then(|v| v.as_str()).unwrap_or("");
            let empty = json!({});
            let arguments = params.get("arguments").unwrap_or(&empty);
            let (text, is_err) = call_tool_as_user(u, name, arguments);
            (
                Some(json!({
                    "content": [{"type": "text", "text": text}],
                    "isError": is_err
                })),
                None,
            )
        }
        "prompts/list" => (Some(json!({"prompts": prompt_list()})), None),
        "prompts/get" => {
            let name = params.get("name").and_then(|v| v.as_str()).unwrap_or("");
            match get_prompt(name, params.get("arguments").unwrap_or(&json!({}))) {
                Some(p) => (Some(p), None),
                None => (None, Some(RpcError { code: -32602, message: format!("unknown prompt: {}", name) })),
            }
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

    fn user() -> UserMapping {
        UserMapping {
            name: "MCPUser1".to_string(),
            lava_url: "https://lava.example.org".to_string(),
            lava_token: "super-secret".to_string(),
        }
    }

    #[test]
    fn whoami_never_leaks_token() {
        let (text, is_err) = call_tool_as_user(&user(), "lava_whoami", &json!({}));
        assert!(!is_err);
        assert!(!text.contains("super-secret"));
        assert!(text.contains("MCPUser1"));
        assert!(text.contains("lava.example.org"));
    }

    #[test]
    fn tools_list_includes_whoami() {
        let (result, err) = handle_rpc(&user(), "tools/list", &json!({}));
        assert!(err.is_none());
        let names: Vec<String> = result.unwrap()["tools"]
            .as_array()
            .unwrap()
            .iter()
            .map(|t| t["name"].as_str().unwrap().to_string())
            .collect();
        assert!(names.contains(&"lava_whoami".to_string()));
    }

    /// initialize announces prompts and carries the usage instructions.
    #[test]
    fn initialize_announces_prompts_and_instructions() {
        let r = handle_rpc(&user(), "initialize", &json!({})).0.unwrap();
        assert!(r["capabilities"].get("prompts").is_some());
        assert!(r["instructions"].as_str().unwrap().contains("lava_set_device_dictionary"));
    }

    /// prompts/get of an unknown name answers JSON-RPC invalid-params.
    #[test]
    fn unknown_prompt_is_invalid_params() {
        let (result, err) = handle_rpc(&user(), "prompts/get", &json!({"name": "nope"}));
        assert!(result.is_none());
        assert_eq!(err.unwrap().code, -32602);
    }

    #[test]
    fn unknown_method_errors() {
        let (result, err) = handle_rpc(&user(), "bogus", &json!({}));
        assert!(result.is_none());
        assert_eq!(err.unwrap().code, -32601);
    }
}
