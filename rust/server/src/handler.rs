// SPDX-License-Identifier: Apache-2.0
// Copyright 2026 lava-toolkit contributors

//! Routes a parsed HttpRequest to a (status, body) response. Kept separate
//! from socket I/O so it's testable by constructing HttpRequest values
//! directly, with no TcpListener involved.

use crate::http::{bearer_token, HttpRequest};
use crate::rpc::handle_rpc;
use crate::users::UserStore;
use serde_json::{json, Value};

/// `reload_token`: the secret required to call POST /admin/reload, read once
/// at startup from LAVA_MCP_RELOAD_TOKEN. `None` means the endpoint is fully
/// disabled -- it responds 404, as if the route didn't exist, rather than
/// 401/403, so an unauthenticated scan doesn't even learn the admin surface
/// is present. This is the "secure by default" choice: reload is off unless
/// an operator explicitly opts in by setting the env var.
pub fn handle(store: &UserStore, reload_token: Option<&str>, req: &HttpRequest) -> (u16, &'static str, String) {
    if req.path == "/healthz" {
        return (200, "text/plain", "ok".to_string());
    }

    if req.path == "/admin/reload" {
        return handle_admin_reload(store, reload_token, req);
    }

    if req.path != "/mcp" {
        return (404, "text/plain", "not found".to_string());
    }
    if req.method != "POST" {
        return (405, "text/plain", "method not allowed".to_string());
    }

    let token = match bearer_token(req.headers.get("authorization").map(|s| s.as_str())) {
        Some(t) => t,
        None => return (401, "text/plain", "missing bearer token".to_string()),
    };

    let user = match store.lookup(&token) {
        Some(u) => u,
        None => {
            eprintln!("auth reject: unknown mcp token");
            return (401, "text/plain", "invalid token".to_string());
        }
    };

    // Only a single JSON-RPC request object is supported: invalid JSON, or
    // valid JSON that is not an object (e.g. a batch array), is a 400.
    let parsed: Value = match serde_json::from_str::<Value>(&req.body) {
        Ok(v) if v.is_object() => v,
        _ => return (400, "text/plain", "invalid json-rpc".to_string()),
    };

    let method = parsed.get("method").and_then(|v| v.as_str()).unwrap_or("");
    let empty = json!({});
    let params = parsed.get("params").unwrap_or(&empty);
    let id = parsed.get("id").cloned().unwrap_or(Value::Null);

    let (result, err) = handle_rpc(&user, method, params);
    if method == "tools/call" {
        // One line per tool call, keyed by the MCP identity, never the LAVA
        // token (same format as python/server).
        let tool = params.get("name").and_then(|v| v.as_str()).unwrap_or("");
        eprintln!("call user={} tool={}", user.name, tool);
    }
    let resp = if let Some(e) = err {
        json!({"jsonrpc": "2.0", "id": id, "error": {"code": e.code, "message": e.message}})
    } else {
        json!({"jsonrpc": "2.0", "id": id, "result": result})
    };

    (200, "application/json", resp.to_string())
}

/// Constant-time byte comparison, for comparing a secret: the time taken
/// does not depend on where the first differing byte is. (Length is not
/// secret here, so an early return on a length mismatch is fine.)
fn ct_eq(a: &[u8], b: &[u8]) -> bool {
    a.len() == b.len() && a.iter().zip(b).fold(0u8, |acc, (x, y)| acc | (x ^ y)) == 0
}

fn handle_admin_reload(store: &UserStore, reload_token: Option<&str>, req: &HttpRequest) -> (u16, &'static str, String) {
    let expected = match reload_token {
        Some(t) => t,
        None => return (404, "text/plain", "not found".to_string()),
    };
    if req.method != "POST" {
        return (405, "text/plain", "method not allowed".to_string());
    }

    let supplied = match bearer_token(req.headers.get("authorization").map(|s| s.as_str())) {
        Some(t) => t,
        None => return (401, "text/plain", "missing bearer token".to_string()),
    };
    if !ct_eq(supplied.as_bytes(), expected.as_bytes()) {
        return (401, "text/plain", "invalid reload token".to_string());
    }

    match store.reload() {
        // On success the mapping was already swapped in atomically by
        // UserStore::reload -- existing/in-flight /mcp requests never see a
        // partially-loaded map. No process restart involved.
        Ok(()) => {
            let body = json!({"reloaded": true, "user_count": store.len()}).to_string();
            (200, "application/json", body)
        }
        // On failure UserStore::reload leaves the previously-loaded mapping
        // untouched (it validates before swapping), so a bad edit to
        // users.json degrades to "reload had no effect" rather than
        // crashing the server or dropping existing users.
        Err(e) => {
            let body = json!({"reloaded": false, "error": e}).to_string();
            (500, "application/json", body)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::users::UserMapping;
    use std::collections::HashMap;

    fn store_with(mappings: Vec<(&str, UserMapping)>) -> UserStore {
        // Tests run in parallel threads of one process, so the pid alone is
        // not unique: add a per-call counter or tests delete each other's file.
        static NEXT: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
        let n = NEXT.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
        let dir = std::env::temp_dir();
        let path = dir.join(format!("lava_mcp_handler_test_{}_{}.json", std::process::id(), n));
        let entries: Vec<Value> = mappings
            .iter()
            .map(|(tok, u)| {
                json!({"mcp_token": tok, "name": u.name, "lava_url": u.lava_url, "lava_token": u.lava_token})
            })
            .collect();
        std::fs::write(&path, Value::Array(entries).to_string()).unwrap();
        let store = UserStore::load(path.to_str().unwrap()).unwrap();
        std::fs::remove_file(&path).unwrap();
        store
    }

    fn req(method: &str, path: &str, headers: HashMap<String, String>, body: &str) -> HttpRequest {
        HttpRequest {
            method: method.to_string(),
            path: path.to_string(),
            headers,
            body: body.to_string(),
        }
    }

    #[test]
    fn healthz_ok_without_auth() {
        let store = store_with(vec![]);
        let (status, _, body) = handle(&store, None, &req("GET", "/healthz", HashMap::new(), ""));
        assert_eq!(status, 200);
        assert_eq!(body, "ok");
    }

    #[test]
    fn missing_token_rejected() {
        let store = store_with(vec![]);
        let (status, _, _) = handle(&store, None, &req("POST", "/mcp", HashMap::new(), "{}"));
        assert_eq!(status, 401);
    }

    #[test]
    fn unknown_token_rejected() {
        let store = store_with(vec![]);
        let mut h = HashMap::new();
        h.insert("authorization".to_string(), "Bearer nope".to_string());
        let (status, _, _) = handle(&store, None, &req("POST", "/mcp", h, "{}"));
        assert_eq!(status, 401);
    }

    #[test]
    fn non_post_to_mcp_rejected() {
        let store = store_with(vec![]);
        let (status, _, _) = handle(&store, None, &req("GET", "/mcp", HashMap::new(), ""));
        assert_eq!(status, 405);
    }

    #[test]
    fn valid_token_routes_to_correct_lava_user() {
        let u1 = UserMapping {
            name: "MCPUser1".to_string(),
            lava_url: "https://a.invalid".to_string(),
            lava_token: "L1".to_string(),
        };
        let u3 = UserMapping {
            name: "MCPUser3".to_string(),
            lava_url: "https://b.invalid".to_string(),
            lava_token: "L2".to_string(),
        };
        let store = store_with(vec![("tok-u1", u1), ("tok-u3", u3)]);

        let body = json!({
            "jsonrpc": "2.0", "id": 1, "method": "tools/call",
            "params": {"name": "lava_whoami", "arguments": {}}
        })
        .to_string();

        for (tok, want_url) in [("tok-u1", "a.invalid"), ("tok-u3", "b.invalid")] {
            let mut h = HashMap::new();
            h.insert("authorization".to_string(), format!("Bearer {}", tok));
            let (status, _, resp_body) = handle(&store, None, &req("POST", "/mcp", h, &body));
            assert_eq!(status, 200);
            assert!(resp_body.contains(want_url), "body: {}", resp_body);
        }
    }

    /// Valid-but-not-an-object JSON (array, number, string) and invalid JSON are all
    /// refused with 400: only single JSON-RPC request objects are supported.
    #[test]
    fn non_object_json_rejected_with_400() {
        let u = UserMapping {
            name: "U".to_string(),
            lava_url: "https://a.invalid".to_string(),
            lava_token: "L".to_string(),
        };
        let store = store_with(vec![("tok", u)]);
        for body in ["[1,2]", "42", "\"str\"", "not json", ""] {
            let mut h = HashMap::new();
            h.insert("authorization".to_string(), "Bearer tok".to_string());
            let (status, _, _) = handle(&store, None, &req("POST", "/mcp", h, body));
            assert_eq!(status, 400, "body {:?}", body);
        }
    }

    /// `ct_eq` is true only for equal byte strings of equal length.
    #[test]
    fn ct_eq_compares_bytes() {
        assert!(ct_eq(b"secret", b"secret"));
        assert!(!ct_eq(b"secret", b"secreT"));
        assert!(!ct_eq(b"secret", b"secre"));
        assert!(ct_eq(b"", b""));
    }

    // --- /admin/reload ---

    #[test]
    fn admin_reload_disabled_by_default_looks_like_404() {
        let store = store_with(vec![]);
        let (status, _, _) = handle(&store, None, &req("POST", "/admin/reload", HashMap::new(), ""));
        // Deliberately indistinguishable from a route that doesn't exist at
        // all -- no 401/403 that would confirm an admin surface is present.
        assert_eq!(status, 404);
    }

    #[test]
    fn admin_reload_rejects_missing_token_when_enabled() {
        let store = store_with(vec![]);
        let (status, _, _) = handle(&store, Some("secret"), &req("POST", "/admin/reload", HashMap::new(), ""));
        assert_eq!(status, 401);
    }

    #[test]
    fn admin_reload_rejects_wrong_token() {
        let store = store_with(vec![]);
        let mut h = HashMap::new();
        h.insert("authorization".to_string(), "Bearer wrong".to_string());
        let (status, _, _) = handle(&store, Some("secret"), &req("POST", "/admin/reload", h, ""));
        assert_eq!(status, 401);
    }

    #[test]
    fn admin_reload_rejects_non_post() {
        let store = store_with(vec![]);
        let mut h = HashMap::new();
        h.insert("authorization".to_string(), "Bearer secret".to_string());
        let (status, _, _) = handle(&store, Some("secret"), &req("GET", "/admin/reload", h, ""));
        assert_eq!(status, 405);
    }

    #[test]
    fn admin_reload_picks_up_new_user_without_restart() {
        // Start with one user, then append a second directly to the file on
        // disk (simulating an operator editing users.json), then trigger a
        // reload over HTTP and confirm the new user is usable immediately.
        let dir = std::env::temp_dir();
        let path = dir.join(format!("lava_mcp_reload_test_{}.json", std::process::id()));
        std::fs::write(
            &path,
            json!([{"mcp_token": "tok-u1", "name": "MCPUser1", "lava_url": "https://a.invalid", "lava_token": "L1"}]).to_string(),
        )
        .unwrap();
        let store = UserStore::load(path.to_str().unwrap()).unwrap();
        assert_eq!(store.len(), 1);
        assert!(store.lookup("tok-u2").is_none());

        std::fs::write(
            &path,
            json!([
                {"mcp_token": "tok-u1", "name": "MCPUser1", "lava_url": "https://a.invalid", "lava_token": "L1"},
                {"mcp_token": "tok-u2", "name": "MCPUser2", "lava_url": "https://a.invalid", "lava_token": "L1"}
            ])
            .to_string(),
        )
        .unwrap();

        let mut h = HashMap::new();
        h.insert("authorization".to_string(), "Bearer secret".to_string());
        let (status, _, body) = handle(&store, Some("secret"), &req("POST", "/admin/reload", h, ""));
        assert_eq!(status, 200);
        assert!(body.contains("\"user_count\":2"));
        assert!(store.lookup("tok-u2").is_some());

        std::fs::remove_file(&path).unwrap();
    }

    #[test]
    fn admin_reload_bad_edit_keeps_previous_mapping_and_does_not_crash() {
        let dir = std::env::temp_dir();
        let path = dir.join(format!("lava_mcp_reload_bad_test_{}.json", std::process::id()));
        std::fs::write(
            &path,
            json!([{"mcp_token": "tok-u1", "name": "MCPUser1", "lava_url": "https://a.invalid", "lava_token": "L1"}]).to_string(),
        )
        .unwrap();
        let store = UserStore::load(path.to_str().unwrap()).unwrap();

        // Corrupt the file (missing lava_token) and reload -- should fail
        // gracefully, not panic, and leave tok-u1 usable.
        std::fs::write(&path, r#"[{"mcp_token":"tok-broken","name":"Broken"}]"#).unwrap();

        let mut h = HashMap::new();
        h.insert("authorization".to_string(), "Bearer secret".to_string());
        let (status, _, body) = handle(&store, Some("secret"), &req("POST", "/admin/reload", h, ""));
        assert_eq!(status, 500);
        assert!(body.contains("\"reloaded\":false"));
        assert!(store.lookup("tok-u1").is_some(), "previous mapping must survive a failed reload");

        std::fs::remove_file(&path).unwrap();
    }
}
