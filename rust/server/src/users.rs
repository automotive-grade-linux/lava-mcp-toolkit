// SPDX-License-Identifier: Apache-2.0
// Copyright 2026 lava-toolkit contributors

//! MCP-token -> LAVA-identity mapping, loaded from a JSON file.

use serde_json::Value;
use std::collections::HashMap;
use std::sync::RwLock;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct UserMapping {
    pub name: String,
    pub lava_url: String,
    pub lava_token: String,
}

/// Validate and index raw JSON mapping-file contents by mcp_token. Pure
/// function (no file I/O) so validation rules are directly unit-testable.
pub fn parse_user_mappings(raw: &str) -> Result<HashMap<String, UserMapping>, String> {
    let entries: Vec<Value> =
        serde_json::from_str(raw).map_err(|e| format!("invalid JSON: {}", e))?;
    let mut by_token = HashMap::new();
    for e in entries {
        let token = e.get("mcp_token").and_then(|v| v.as_str()).unwrap_or("");
        let name = e.get("name").and_then(|v| v.as_str()).unwrap_or("").to_string();
        let lava_url = e.get("lava_url").and_then(|v| v.as_str()).unwrap_or("");
        let lava_token = e.get("lava_token").and_then(|v| v.as_str()).unwrap_or("");
        if token.is_empty() || lava_url.is_empty() || lava_token.is_empty() {
            return Err(format!(
                "entry {:?} missing mcp_token/lava_url/lava_token",
                name
            ));
        }
        by_token.insert(
            token.to_string(),
            UserMapping {
                name,
                lava_url: lava_url.to_string(),
                lava_token: lava_token.to_string(),
            },
        );
    }
    Ok(by_token)
}

pub struct UserStore {
    path: String,
    by_token: RwLock<HashMap<String, UserMapping>>,
}

impl UserStore {
    pub fn load(path: &str) -> Result<Self, String> {
        let raw = std::fs::read_to_string(path)
            .map_err(|e| format!("reading users file {}: {}", path, e))?;
        let by_token = parse_user_mappings(&raw)?;
        Ok(UserStore {
            path: path.to_string(),
            by_token: RwLock::new(by_token),
        })
    }

    pub fn reload(&self) -> Result<(), String> {
        let raw = std::fs::read_to_string(&self.path)
            .map_err(|e| format!("reading users file {}: {}", self.path, e))?;
        let m = parse_user_mappings(&raw)?;
        *self.by_token.write().unwrap() = m;
        Ok(())
    }

    pub fn lookup(&self, mcp_token: &str) -> Option<UserMapping> {
        self.by_token.read().unwrap().get(mcp_token).cloned()
    }

    /// Number of currently loaded mappings, exposed for the /admin/reload
    /// response so a caller can sanity-check the reload actually picked up
    /// the change they made (e.g. count went from 3 to 4).
    pub fn len(&self) -> usize {
        self.by_token.read().unwrap().len()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn valid_multi_user() {
        let raw = r#"[
            {"mcp_token":"tok-u1","name":"MCPUser1","lava_url":"https://lava.example.org","lava_token":"L1"},
            {"mcp_token":"tok-u2","name":"MCPUser2","lava_url":"https://lava.example.org","lava_token":"L1"},
            {"mcp_token":"tok-u3","name":"MCPUser3","lava_url":"https://lava.example.org","lava_token":"L2"}
        ]"#;
        let m = parse_user_mappings(raw).unwrap();
        assert_eq!(m.len(), 3);
        assert_eq!(m["tok-u1"].lava_token, m["tok-u2"].lava_token);
        assert_ne!(m["tok-u3"].lava_token, m["tok-u1"].lava_token);
    }

    #[test]
    fn rejects_missing_fields() {
        let raw = r#"[{"mcp_token":"tok","name":"X"}]"#;
        assert!(parse_user_mappings(raw).is_err());
    }

    #[test]
    fn rejects_invalid_json() {
        assert!(parse_user_mappings("not json").is_err());
    }

    #[test]
    fn store_load_and_lookup() {
        let dir = std::env::temp_dir();
        let path = dir.join(format!("lava_mcp_users_test_{}.json", std::process::id()));
        std::fs::write(
            &path,
            r#"[{"mcp_token":"abc","name":"Test","lava_url":"https://x","lava_token":"y"}]"#,
        )
        .unwrap();

        let store = UserStore::load(path.to_str().unwrap()).unwrap();
        let u = store.lookup("abc").unwrap();
        assert_eq!(u.name, "Test");
        assert!(store.lookup("missing").is_none());

        std::fs::remove_file(&path).unwrap();
    }
}
