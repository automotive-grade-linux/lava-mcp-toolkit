// SPDX-License-Identifier: Apache-2.0
// Copyright 2026 lava-toolkit contributors

//! Minimal, dependency-free HTTP/1.1 request parsing and response building.
//! Intentionally does not support chunked transfer-encoding, keep-alive
//! pipelining, or HTTPS -- run this behind a reverse proxy for TLS, per the
//! README. Good enough for a JSON-RPC-over-POST MCP transport.

use std::collections::HashMap;

#[derive(Debug, PartialEq, Eq)]
pub struct HttpRequest {
    pub method: String,
    pub path: String,
    pub headers: HashMap<String, String>,
    pub body: String,
}

/// Parse a complete raw HTTP/1.1 request (request line + headers + CRLFCRLF +
/// body, body length assumed to already match Content-Length). Pure, no I/O.
pub fn parse_request(raw: &str) -> Option<HttpRequest> {
    let sep = raw.find("\r\n\r\n")?;
    let head = &raw[..sep];
    let body = raw[sep + 4..].to_string();

    let mut lines = head.split("\r\n");
    let request_line = lines.next()?;
    let mut parts = request_line.split_whitespace();
    let method = parts.next()?.to_string();
    let path = parts.next()?.to_string();

    let mut headers = HashMap::new();
    for line in lines {
        if let Some((k, v)) = line.split_once(':') {
            headers.insert(k.trim().to_lowercase(), v.trim().to_string());
        }
    }

    Some(HttpRequest {
        method,
        path,
        headers,
        body,
    })
}

/// Extract a bearer token from an Authorization header value. Pure.
pub fn bearer_token(auth_header: Option<&str>) -> Option<String> {
    let h = auth_header?;
    let prefix = "Bearer ";
    if let Some(rest) = h.strip_prefix(prefix) {
        let t = rest.trim();
        if !t.is_empty() {
            return Some(t.to_string());
        }
    }
    None
}

/// Build a full HTTP/1.1 response.
pub fn build_response(status: u16, reason: &str, content_type: &str, body: &str) -> String {
    // RFC 7235: a 401 must say how to authenticate.
    let www_auth = if status == 401 { "WWW-Authenticate: Bearer realm=\"lava-mcp\"\r\n" } else { "" };
    format!(
        "HTTP/1.1 {} {}\r\n{}Content-Type: {}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
        status,
        reason,
        www_auth,
        content_type,
        body.as_bytes().len(),
        body
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parse_request_basic_get() {
        let raw = "GET /healthz HTTP/1.1\r\nHost: x\r\n\r\n";
        let req = parse_request(raw).unwrap();
        assert_eq!(req.method, "GET");
        assert_eq!(req.path, "/healthz");
        assert_eq!(req.body, "");
    }

    #[test]
    fn parse_request_post_with_body_and_auth_header() {
        let raw = "POST /mcp HTTP/1.1\r\nAuthorization: Bearer abc123\r\nContent-Length: 13\r\n\r\n{\"jsonrpc\":1}";
        let req = parse_request(raw).unwrap();
        assert_eq!(req.method, "POST");
        assert_eq!(req.path, "/mcp");
        assert_eq!(req.headers.get("authorization").unwrap(), "Bearer abc123");
        assert_eq!(req.body, "{\"jsonrpc\":1}");
    }

    #[test]
    fn parse_request_none_when_no_header_terminator() {
        assert!(parse_request("GET / HTTP/1.1").is_none());
    }

    #[test]
    fn bearer_token_valid() {
        assert_eq!(bearer_token(Some("Bearer abc")), Some("abc".to_string()));
    }

    #[test]
    fn bearer_token_missing_prefix() {
        assert_eq!(bearer_token(Some("abc")), None);
    }

    #[test]
    fn bearer_token_none_header() {
        assert_eq!(bearer_token(None), None);
    }

    #[test]
    fn bearer_token_empty_after_prefix() {
        assert_eq!(bearer_token(Some("Bearer ")), None);
    }

    #[test]
    fn build_response_includes_content_length() {
        let resp = build_response(200, "OK", "text/plain", "hi");
        assert!(resp.contains("Content-Length: 2"));
        assert!(resp.starts_with("HTTP/1.1 200 OK"));
        assert!(resp.ends_with("hi"));
    }

    /// RFC 7235: a 401 carries WWW-Authenticate; other statuses must not.
    #[test]
    fn build_response_401_has_www_authenticate_only_for_401() {
        assert!(build_response(401, "Unauthorized", "text/plain", "x").contains("WWW-Authenticate: Bearer"));
        assert!(!build_response(200, "OK", "text/plain", "x").contains("WWW-Authenticate"));
    }
}
