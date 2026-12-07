// SPDX-License-Identifier: Apache-2.0
// Copyright 2026 lava-toolkit contributors

//! lava-mcp-server: MCP (Model Context Protocol) server, HTTP transport.
//!
//! Multi-tenant: each caller authenticates with its own MCP token (Bearer);
//! the server maps that token to a LAVA user/token via `users.json` and uses
//! those credentials for the backend call (sent in-process over
//! rustls, see `lava_client.rs`; the token is never in a process argv). LAVA tokens never reach the caller or the model.
//!
//! Env:
//!   LAVA_MCP_USERS_FILE   path to JSON mapping file (default: ./users.json)
//!   LAVA_MCP_ADDR         listen address, host:port (default: 127.0.0.1:8787)
//!   LAVA_MCP_RELOAD_TOKEN optional; if set, enables POST /admin/reload
//!                         (Authorization: Bearer <this value>) to re-read
//!                         users.json without restarting the process. Unset
//!                         by default -- the endpoint then responds 404.
//!
//! Build: cargo build --release
//! Test:  cargo test

mod handler;
mod http;
mod lava_client;
mod prompts;
mod rpc;
mod tools;
mod users;

use http::{build_response, parse_request};
use std::io::{Read, Write};
use std::net::{TcpListener, TcpStream};
use std::sync::Arc;
use users::UserStore;

/// Largest request body accepted (bytes); bigger ones get 413 and are not
/// read. A job definition is a few KiB, so this is generous.
const MAX_BODY_BYTES: usize = 10 * 1024 * 1024;

/// How long a client may stall on one socket read before the connection is
/// dropped, so a slow or silent client cannot hold a thread forever.
const READ_TIMEOUT: std::time::Duration = std::time::Duration::from_secs(30);

/// Everything a connection-handling thread needs, bundled so it can be
/// shared via a single `Arc` clone per connection instead of two.
struct AppState {
    store: UserStore,
    reload_token: Option<String>,
}

/// Reads one full HTTP request (headers + Content-Length body) off `stream`,
/// routes it, and writes the response. Separated from `main` so the
/// integration test can drive it directly against a real socket pair.
fn serve_one_connection(mut stream: TcpStream, state: Arc<AppState>) {
    // A timed-out read returns Err, which the loops below treat as "give up".
    let _ = stream.set_read_timeout(Some(READ_TIMEOUT));
    let mut buf = Vec::new();
    let mut chunk = [0u8; 4096];

    // Read until we have the header terminator.
    let header_end = loop {
        match stream.read(&mut chunk) {
            Ok(0) => return,
            Ok(n) => {
                buf.extend_from_slice(&chunk[..n]);
                if let Some(pos) = find_subslice(&buf, b"\r\n\r\n") {
                    break pos;
                }
                if buf.len() > 1_000_000 {
                    return; // guard against unbounded header growth
                }
            }
            Err(_) => return,
        }
    };

    // Determine Content-Length (if any) and read the remaining body bytes.
    let head_str = String::from_utf8_lossy(&buf[..header_end]).to_string();
    let content_length: usize = head_str
        .split("\r\n")
        .find_map(|l| {
            let (k, v) = l.split_once(':')?;
            if k.trim().eq_ignore_ascii_case("content-length") {
                v.trim().parse().ok()
            } else {
                None
            }
        })
        .unwrap_or(0);

    if content_length > MAX_BODY_BYTES {
        let resp = build_response(413, "Payload Too Large", "text/plain", "payload too large");
        let _ = stream.write_all(resp.as_bytes());
        return;
    }

    let body_have = buf.len() - (header_end + 4);
    let mut remaining = content_length.saturating_sub(body_have);
    while remaining > 0 {
        match stream.read(&mut chunk) {
            Ok(0) => break,
            Ok(n) => {
                let take = n.min(remaining);
                buf.extend_from_slice(&chunk[..take]);
                remaining -= take;
            }
            Err(_) => break,
        }
    }

    let raw = String::from_utf8_lossy(&buf).to_string();
    let (status, content_type, body) = match parse_request(&raw) {
        Some(req) => handler::handle(&state.store, state.reload_token.as_deref(), &req),
        None => (400, "text/plain", "bad request".to_string()),
    };

    let reason = match status {
        200 => "OK",
        400 => "Bad Request",
        401 => "Unauthorized",
        404 => "Not Found",
        405 => "Method Not Allowed",
        413 => "Payload Too Large",
        500 => "Internal Server Error",
        _ => "Error",
    };
    let response = build_response(status, reason, content_type, &body);
    let _ = stream.write_all(response.as_bytes());
}

fn find_subslice(haystack: &[u8], needle: &[u8]) -> Option<usize> {
    haystack
        .windows(needle.len())
        .position(|w| w == needle)
}

fn main() {
    let users_file = std::env::var("LAVA_MCP_USERS_FILE").unwrap_or_else(|_| "users.json".to_string());
    let store = match UserStore::load(&users_file) {
        Ok(s) => s,
        Err(e) => {
            eprintln!("lava-mcp-server: {}", e);
            std::process::exit(1);
        }
    };

    let reload_token = std::env::var("LAVA_MCP_RELOAD_TOKEN").ok().filter(|s| !s.is_empty());
    if reload_token.is_some() {
        eprintln!("lava-mcp-server: POST /admin/reload enabled");
    } else {
        eprintln!("lava-mcp-server: POST /admin/reload disabled (set LAVA_MCP_RELOAD_TOKEN to enable)");
    }

    let state = Arc::new(AppState { store, reload_token });

    let addr = std::env::var("LAVA_MCP_ADDR").unwrap_or_else(|_| "127.0.0.1:8787".to_string());
    let listener = TcpListener::bind(&addr).unwrap_or_else(|e| {
        eprintln!("lava-mcp-server: failed to bind {}: {}", addr, e);
        std::process::exit(1);
    });
    eprintln!("lava-mcp-server listening on {} (users file: {})", addr, users_file);

    for stream in listener.incoming() {
        match stream {
            Ok(s) => {
                let state = Arc::clone(&state);
                std::thread::spawn(move || serve_one_connection(s, state));
            }
            Err(_) => continue,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn write_users_file(entries: &[(&str, &str, &str, &str)]) -> String {
        let dir = std::env::temp_dir();
        let path = dir.join(format!("lava_mcp_server_it_{}_{}.json", std::process::id(), rand_suffix()));
        let arr: Vec<_> = entries
            .iter()
            .map(|(tok, name, url, ltok)| {
                json!({"mcp_token": tok, "name": name, "lava_url": url, "lava_token": ltok})
            })
            .collect();
        std::fs::write(&path, json!(arr).to_string()).unwrap();
        path.to_str().unwrap().to_string()
    }

    fn rand_suffix() -> u64 {
        use std::time::{SystemTime, UNIX_EPOCH};
        SystemTime::now().duration_since(UNIX_EPOCH).unwrap().subsec_nanos() as u64
    }

    /// Full integration test: real TcpListener on an ephemeral port, real
    /// TcpStream client, exercising the exact `serve_one_connection` path
    /// used by `main`.
    #[test]
    fn end_to_end_auth_and_routing() {
        let users_path = write_users_file(&[
            ("tok-u1", "MCPUser1", "https://a.invalid", "L1"),
            ("tok-u3", "MCPUser3", "https://b.invalid", "L2"),
        ]);
        let store = UserStore::load(&users_path).unwrap();
        let state = Arc::new(AppState { store, reload_token: None });

        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let port = listener.local_addr().unwrap().port();

        let server_state = Arc::clone(&state);
        let handle = std::thread::spawn(move || {
            for _ in 0..3 {
                if let Ok((stream, _)) = listener.accept() {
                    let s = Arc::clone(&server_state);
                    serve_one_connection(stream, s);
                }
            }
        });

        // 1. missing token -> 401
        let resp = send_raw(port, "POST /mcp HTTP/1.1\r\nContent-Length: 2\r\n\r\n{}");
        assert!(resp.starts_with("HTTP/1.1 401"));

        // 2. valid token for MCPUser1 -> whoami shows a.invalid
        let body = json!({
            "jsonrpc": "2.0", "id": 1, "method": "tools/call",
            "params": {"name": "lava_whoami", "arguments": {}}
        })
        .to_string();
        let req = format!(
            "POST /mcp HTTP/1.1\r\nAuthorization: Bearer tok-u1\r\nContent-Length: {}\r\n\r\n{}",
            body.len(),
            body
        );
        let resp = send_raw(port, &req);
        assert!(resp.contains("200"));
        assert!(resp.contains("a.invalid"));

        // 3. valid token for MCPUser3 -> whoami shows b.invalid
        let req3 = format!(
            "POST /mcp HTTP/1.1\r\nAuthorization: Bearer tok-u3\r\nContent-Length: {}\r\n\r\n{}",
            body.len(),
            body
        );
        let resp3 = send_raw(port, &req3);
        assert!(resp3.contains("b.invalid"));

        handle.join().unwrap();
        std::fs::remove_file(&users_path).unwrap();
    }

    /// End-to-end hot-reload over a real socket: edit users.json on disk,
    /// POST /admin/reload with the reload token, confirm the new user works
    /// on the very next request -- no process restart anywhere in this test.
    #[test]
    fn end_to_end_hot_reload_without_restart() {
        let users_path = write_users_file(&[("tok-u1", "MCPUser1", "https://a.invalid", "L1")]);
        let store = UserStore::load(&users_path).unwrap();
        let state = Arc::new(AppState {
            store,
            reload_token: Some("reload-secret".to_string()),
        });

        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let port = listener.local_addr().unwrap().port();

        let server_state = Arc::clone(&state);
        let handle = std::thread::spawn(move || {
            for _ in 0..3 {
                if let Ok((stream, _)) = listener.accept() {
                    let s = Arc::clone(&server_state);
                    serve_one_connection(stream, s);
                }
            }
        });

        // 1. tok-u2 doesn't exist yet -> 401
        let resp = send_raw(
            port,
            "POST /mcp HTTP/1.1\r\nAuthorization: Bearer tok-u2\r\nContent-Length: 2\r\n\r\n{}",
        );
        assert!(resp.starts_with("HTTP/1.1 401"));

        // 2. operator edits users.json on disk to add tok-u2
        std::fs::write(
            &users_path,
            json!([
                {"mcp_token": "tok-u1", "name": "MCPUser1", "lava_url": "https://a.invalid", "lava_token": "L1"},
                {"mcp_token": "tok-u2", "name": "MCPUser2", "lava_url": "https://c.invalid", "lava_token": "L3"}
            ])
            .to_string(),
        )
        .unwrap();

        // 3. trigger reload over HTTP
        let reload_req = "POST /admin/reload HTTP/1.1\r\nAuthorization: Bearer reload-secret\r\nContent-Length: 0\r\n\r\n";
        let reload_resp = send_raw(port, reload_req);
        assert!(reload_resp.starts_with("HTTP/1.1 200"));
        assert!(reload_resp.contains("\"user_count\":2"));

        // 4. tok-u2 now works, without restarting the server process
        let body = json!({
            "jsonrpc": "2.0", "id": 1, "method": "tools/call",
            "params": {"name": "lava_whoami", "arguments": {}}
        })
        .to_string();
        let req2 = format!(
            "POST /mcp HTTP/1.1\r\nAuthorization: Bearer tok-u2\r\nContent-Length: {}\r\n\r\n{}",
            body.len(),
            body
        );
        let resp2 = send_raw(port, &req2);
        assert!(resp2.contains("200"));
        assert!(resp2.contains("c.invalid"));

        handle.join().unwrap();
        std::fs::remove_file(&users_path).unwrap();
    }

    fn send_raw(port: u16, raw: &str) -> String {
        let mut stream = TcpStream::connect(("127.0.0.1", port)).unwrap();
        stream.write_all(raw.as_bytes()).unwrap();
        stream.shutdown(std::net::Shutdown::Write).ok();
        let mut resp = String::new();
        stream.read_to_string(&mut resp).ok();
        resp
    }

    /// A request announcing a body above MAX_BODY_BYTES is refused with 413
    /// before any of the body is read.
    #[test]
    fn oversize_content_length_is_413() {
        let users_path = write_users_file(&[("tok", "U", "https://a.invalid", "L")]);
        let store = UserStore::load(&users_path).unwrap();
        let state = Arc::new(AppState { store, reload_token: None });
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let port = listener.local_addr().unwrap().port();
        let handle = std::thread::spawn(move || {
            let (stream, _) = listener.accept().unwrap();
            serve_one_connection(stream, state);
        });

        let req = format!(
            "POST /mcp HTTP/1.1\r\nAuthorization: Bearer tok\r\nContent-Length: {}\r\n\r\n",
            MAX_BODY_BYTES + 1
        );
        let resp = send_raw(port, &req);
        handle.join().unwrap();
        std::fs::remove_file(&users_path).unwrap();
        assert!(resp.starts_with("HTTP/1.1 413"), "got: {}", resp);
    }
}
