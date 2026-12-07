// SPDX-License-Identifier: Apache-2.0
// Copyright 2026 lava-toolkit contributors

//! LAVA REST API client.
//!
//! Flow of one request (`LavaClient::do_request`):
//!   1. `build_url` makes the full URL (pure, unit-tested).
//!   2. A `ureq` agent sends it in-process over rustls (TLS). The token is
//!      only ever a header value in this process's memory: it is never in
//!      argv, so it cannot be read with `ps` or `/proc/<pid>/cmdline`
//!      (that was the problem with the earlier `curl` subprocess).
//!   3. HTTP 4xx/5xx is a normal result `(status, body, None)`, as before;
//!      only transport failures (DNS, TLS, timeout) return `Some(error)`.
//!
//! Redirects are NOT followed (`redirects(0)`): a redirect to another host
//! must never receive the `Authorization` header. A 60 s timeout bounds
//! every call so a hung LAVA cannot block a server thread forever.

use serde_json::Value;
use std::io::Read;
use std::time::Duration;

/// Upper bound for one request, connect + send + receive.
const TIMEOUT: Duration = Duration::from_secs(60);

/// Largest response body we read. LAVA job logs can be big, but an
/// unbounded read would let a bad server exhaust memory.
const MAX_BODY_BYTES: u64 = 32 * 1024 * 1024;

pub struct LavaClient {
    pub base_url: String,
    pub token: String,
}

/// What the tools need from a LAVA client. A trait so that tests can
/// replace the network with a recorder.
pub trait Api {
    /// Base URL of the LAVA instance (no trailing slash).
    fn base_url(&self) -> &str;
    /// Send one request; same contract as `LavaClient::do_request`.
    fn request(&self, method: &str, path: &str, query: &[(&str, &str)], body: Option<&Value>) -> (u16, String, Option<String>);
}

impl Api for LavaClient {
    fn base_url(&self) -> &str {
        &self.base_url
    }
    fn request(&self, method: &str, path: &str, query: &[(&str, &str)], body: Option<&Value>) -> (u16, String, Option<String>) {
        self.do_request(method, path, query, body)
    }
}

impl LavaClient {
    pub fn new(base_url: &str, token: &str) -> Self {
        LavaClient {
            base_url: base_url.trim_end_matches('/').to_string(),
            token: token.to_string(),
        }
    }

    /// Construct the full request URL for a given path + query params. Pure,
    /// no network.
    pub fn build_url(&self, path: &str, query: &[(&str, &str)]) -> String {
        build_url(&self.base_url, path, query)
    }

    /// Send the request and return `(status, body, transport_error)`.
    ///
    /// Inputs: HTTP method, API path, query pairs, optional JSON body.
    /// Output: an HTTP error status is NOT an error here (status >= 400 with
    /// the body); `Some(msg)` is only for failures before a response exists.
    pub fn do_request(
        &self,
        method: &str,
        path: &str,
        query: &[(&str, &str)],
        body: Option<&Value>,
    ) -> (u16, String, Option<String>) {
        let url = self.build_url(path, query);
        let agent = ureq::AgentBuilder::new()
            .timeout(TIMEOUT)
            .redirects(0)
            .build();
        let req = agent
            .request(method, &url)
            .set("Authorization", &format!("Token {}", self.token))
            .set("Accept", "application/json");
        let result = match body {
            Some(b) => req
                .set("Content-Type", "application/json")
                .send_string(&b.to_string()),
            None => req.call(),
        };
        match result {
            Ok(resp) => read_response(resp),
            // 4xx/5xx: ureq reports it as an error, we treat it as a result.
            Err(ureq::Error::Status(_, resp)) => read_response(resp),
            Err(e) => (0, String::new(), Some(format!("request failed: {}", scrub(&e.to_string(), &self.token)))),
        }
    }
}

/// Turn a ureq response into `(status, body, error)`, reading at most
/// `MAX_BODY_BYTES` of the body.
fn read_response(resp: ureq::Response) -> (u16, String, Option<String>) {
    let status = resp.status();
    let mut buf = Vec::new();
    match resp.into_reader().take(MAX_BODY_BYTES).read_to_end(&mut buf) {
        Ok(_) => (status, String::from_utf8_lossy(&buf).to_string(), None),
        Err(e) => (0, String::new(), Some(format!("reading response failed: {}", e))),
    }
}

/// Remove the token from an error message, in case a lower layer ever
/// echoes request headers. Defense in depth; costs nothing.
fn scrub(msg: &str, token: &str) -> String {
    if token.is_empty() {
        msg.to_string()
    } else {
        msg.replace(token, "<redacted>")
    }
}

/// Pure URL builder shared by LavaClient and its tests.
pub fn build_url(base_url: &str, path: &str, query: &[(&str, &str)]) -> String {
    let base = base_url.trim_end_matches('/');
    let path = if path.starts_with('/') {
        path.to_string()
    } else {
        format!("/{}", path)
    };
    let mut url = format!("{}/api/v0.2{}", base, path);
    let pairs: Vec<String> = query
        .iter()
        .filter(|(_, v)| !v.is_empty())
        .map(|(k, v)| format!("{}={}", urlencode(k), urlencode(v)))
        .collect();
    if !pairs.is_empty() {
        url.push('?');
        url.push_str(&pairs.join("&"));
    }
    url
}

fn urlencode(s: &str) -> String {
    let mut out = String::new();
    for b in s.bytes() {
        match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => {
                out.push(b as char)
            }
            _ => out.push_str(&format!("%{:02X}", b)),
        }
    }
    out
}

/// Render an HTTP outcome as (text-for-model, is_error). Pure function.
pub fn format_result(status: u16, body: &str, err: &Option<String>) -> (String, bool) {
    if let Some(e) = err {
        return (format!("request error: {}", e), true);
    }
    (format!("HTTP {}\n{}", status, body), status >= 400)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn build_url_no_query() {
        let got = build_url("https://lava.example.org/", "jobs/", &[]);
        assert_eq!(got, "https://lava.example.org/api/v0.2/jobs/");
    }

    #[test]
    fn build_url_trims_trailing_slashes() {
        let got = build_url("https://lava.example.org///", "/devices/", &[]);
        assert!(got.starts_with("https://lava.example.org/api/v0.2/devices/"));
    }

    #[test]
    fn build_url_drops_empty_query_values() {
        let got = build_url(
            "https://lava.example.org",
            "/jobs/",
            &[("state", ""), ("health", "Complete")],
        );
        assert!(!got.contains("state="));
        assert!(got.contains("health=Complete"));
    }

    #[test]
    fn format_result_network_error() {
        let (text, is_err) = format_result(0, "", &Some("boom".to_string()));
        assert!(is_err);
        assert!(text.contains("boom"));
    }

    #[test]
    fn format_result_http_error_status() {
        let (_, is_err) = format_result(404, "not found", &None);
        assert!(is_err);
    }

    #[test]
    fn format_result_http_success_status() {
        let (text, is_err) = format_result(200, "{\"ok\":true}", &None);
        assert!(!is_err);
        assert!(text.contains("HTTP 200"));
    }

    /// `scrub` replaces the token in an error message and leaves messages alone
    /// when there is no token.
    #[test]
    fn scrub_removes_token() {
        assert_eq!(scrub("bad header Token abc123 here", "abc123"), "bad header Token <redacted> here");
        assert_eq!(scrub("nothing", ""), "nothing");
    }

    /// Serve exactly one canned HTTP response on loopback and return the
    /// port plus a handle yielding the raw request bytes the client sent.
    fn one_shot_server(status_line: &'static str, body: &'static str)
        -> (u16, std::thread::JoinHandle<String>)
    {
        use std::io::{Read, Write};
        use std::net::TcpListener;
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let port = listener.local_addr().unwrap().port();
        let handle = std::thread::spawn(move || {
            let (mut stream, _) = listener.accept().unwrap();
            // A client may send headers and body in separate packets: read
            // until the headers end and Content-Length body bytes arrived.
            let mut buf = Vec::new();
            let mut chunk = [0u8; 4096];
            loop {
                let n = stream.read(&mut chunk).unwrap();
                buf.extend_from_slice(&chunk[..n]);
                let text = String::from_utf8_lossy(&buf).to_string();
                if let Some(end) = text.find("\r\n\r\n") {
                    let len = text[..end]
                        .lines()
                        .find_map(|l| l.to_lowercase().strip_prefix("content-length:").map(|v| v.trim().parse::<usize>().unwrap_or(0)))
                        .unwrap_or(0);
                    if buf.len() >= end + 4 + len { break; }
                }
                if n == 0 { break; }
            }
            let response = format!(
                "HTTP/1.1 {}\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
                status_line, body.len(), body
            );
            stream.write_all(response.as_bytes()).unwrap();
            String::from_utf8_lossy(&buf).to_string()
        });
        (port, handle)
    }

    /// Integration: real socket, real ureq. Checks the auth header is sent
    /// and a 200 body comes back.
    #[test]
    fn do_request_sends_token_header_and_returns_body() {
        let (port, server) = one_shot_server("200 OK", "{\"count\":1}");
        let client = LavaClient::new(&format!("http://127.0.0.1:{}", port), "tok");
        let (status, body, err) = client.do_request("GET", "/jobs/", &[], None);
        let request = server.join().unwrap();
        assert!(err.is_none(), "unexpected error: {:?}", err);
        assert_eq!(status, 200);
        assert!(body.contains("count"));
        assert!(request.contains("Authorization: Token tok") || request.contains("authorization: Token tok"));
    }

    /// HTTP error statuses are results, not transport errors.
    #[test]
    fn do_request_404_is_a_result_not_an_error() {
        let (port, server) = one_shot_server("404 Not Found", "{\"detail\":\"nope\"}");
        let client = LavaClient::new(&format!("http://127.0.0.1:{}", port), "tok");
        let (status, body, err) = client.do_request("GET", "/jobs/9/", &[], None);
        server.join().unwrap();
        assert!(err.is_none());
        assert_eq!(status, 404);
        assert!(body.contains("nope"));
    }

    /// POST sends the JSON body and content type.
    #[test]
    fn do_request_post_sends_json_body() {
        let (port, server) = one_shot_server("201 Created", "{}");
        let client = LavaClient::new(&format!("http://127.0.0.1:{}", port), "tok");
        let body = serde_json::json!({"definition": "job: yaml"});
        let (status, _, err) = client.do_request("POST", "/jobs/", &[], Some(&body));
        let request = server.join().unwrap();
        assert!(err.is_none());
        assert_eq!(status, 201);
        assert!(request.to_lowercase().contains("content-type: application/json"));
        assert!(request.contains("job: yaml"));
    }

    /// A redirect must not be followed (token must never leave the host).
    #[test]
    fn do_request_does_not_follow_redirects() {
        let (port, server) = one_shot_server("302 Found", "");
        let client = LavaClient::new(&format!("http://127.0.0.1:{}", port), "tok");
        let (status, _, err) = client.do_request("GET", "/jobs/", &[], None);
        server.join().unwrap();
        assert!(err.is_none());
        assert_eq!(status, 302);
    }

    /// Nothing listening: a transport error, status 0.
    #[test]
    fn do_request_connection_refused_is_transport_error() {
        // Bind then drop to get a port that is very likely closed.
        let port = std::net::TcpListener::bind("127.0.0.1:0").unwrap().local_addr().unwrap().port();
        let client = LavaClient::new(&format!("http://127.0.0.1:{}", port), "tok");
        let (status, _, err) = client.do_request("GET", "/jobs/", &[], None);
        assert_eq!(status, 0);
        assert!(err.is_some());
    }
}
