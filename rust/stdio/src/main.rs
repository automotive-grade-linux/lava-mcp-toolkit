// SPDX-License-Identifier: Apache-2.0
// Copyright 2026 lava-toolkit contributors

//! lava-mcp-stdio: MCP (Model Context Protocol) server, stdio transport.
//!
//! Single identity per process: one LAVA user/token, taken from the
//! environment. The OS process boundary is the auth boundary. For multiple
//! independent MCP users mapped to possibly-different LAVA users behind one
//! shared, network-reachable server, use the sibling `server` variant.
//!
//! Env:
//!   LAVA_URL    e.g. https://lava.automotivelinux.org   (required)
//!   LAVA_TOKEN  API token created in the LAVA web UI     (required)
//!
//! Outbound LAVA calls use an in-process HTTPS client (`ureq` + rustls);
//! no `curl` binary is needed and the token never appears in a process argv.
//!
//! Build: cargo build --release
//! Test:  cargo test

mod lava_client;
mod prompts;
mod rpc;
mod tools;

use lava_client::LavaClient;
use serde_json::{json, Value};
use std::io::{self, BufRead, Write};

fn main() {
    let base = std::env::var("LAVA_URL").unwrap_or_default();
    let token = std::env::var("LAVA_TOKEN").unwrap_or_default();
    if base.is_empty() || token.is_empty() {
        eprintln!("lava-mcp-stdio: LAVA_URL and LAVA_TOKEN must be set in the environment");
        std::process::exit(1);
    }
    let client = LavaClient::new(&base, &token);

    let stdin = io::stdin();
    let stdout = io::stdout();
    let mut out = stdout.lock();

    for line in stdin.lock().lines() {
        let line = match line {
            Ok(l) => l,
            Err(_) => break,
        };
        let line = line.trim();
        if line.is_empty() {
            continue;
        }

        let req: Value = match serde_json::from_str(line) {
            Ok(v) => v,
            Err(_) => continue,
        };

        let method = req.get("method").and_then(|v| v.as_str()).unwrap_or("");
        if method == "notifications/initialized" {
            continue; // no response for notifications
        }
        let id = match req.get("id") {
            Some(v) => v.clone(),
            None => continue, // any other notification: no response
        };

        let empty_params = json!({});
        let params = req.get("params").unwrap_or(&empty_params);
        let (result, err) = rpc::handle_rpc(&client, method, params);

        let resp = if let Some(e) = err {
            json!({"jsonrpc": "2.0", "id": id, "error": {"code": e.code, "message": e.message}})
        } else {
            json!({"jsonrpc": "2.0", "id": id, "result": result})
        };

        let _ = writeln!(out, "{}", resp);
        let _ = out.flush();
    }
}
