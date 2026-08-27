// SPDX-License-Identifier: Apache-2.0
// Copyright 2026 lava-toolkit contributors

//! LAVA REST API client.
//!
//! Deliberately shells out to the system `curl` binary rather than pulling in
//! an HTTP+TLS crate: this toolchain has no built-in TLS, and curl is already
//! one of the three supported access methods documented in `lava-skill.md`
//! (MCP tool / lavacli / direct curl). `build_curl_args` and `parse_curl_output`
//! are pure functions, independently unit-tested without ever invoking curl.

use serde_json::Value;
use std::process::Command;

pub struct LavaClient {
    pub base_url: String,
    pub token: String,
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

    /// Run the request via `curl` and return (status, body, error).
    pub fn do_request(
        &self,
        method: &str,
        path: &str,
        query: &[(&str, &str)],
        body: Option<&Value>,
    ) -> (u16, String, Option<String>) {
        let url = self.build_url(path, query);
        let args = build_curl_args(method, &url, &self.token, body);
        match Command::new("curl").args(&args).output() {
            Ok(out) => {
                if !out.status.success() && out.stdout.is_empty() {
                    let stderr = String::from_utf8_lossy(&out.stderr).to_string();
                    return (0, String::new(), Some(format!("curl failed: {}", stderr)));
                }
                let raw = String::from_utf8_lossy(&out.stdout).to_string();
                match parse_curl_output(&raw) {
                    Some((status, text)) => (status, text, None),
                    None => (0, String::new(), Some("could not parse curl output".to_string())),
                }
            }
            Err(e) => (0, String::new(), Some(format!("failed to spawn curl: {}", e))),
        }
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

/// Build the argv passed to `curl`. Always requests `-s -o /dev/stderr` style
/// separation is avoided in favor of a trailing status-code marker line, so
/// stdout is `<body>\n<status>` and easy to split unambiguously even if the
/// body itself contains newlines.
pub fn build_curl_args(method: &str, url: &str, token: &str, body: Option<&Value>) -> Vec<String> {
    let mut args: Vec<String> = vec![
        "-s".into(),
        "-X".into(),
        method.to_string(),
        "-H".into(),
        format!("Authorization: Token {}", token),
        "-H".into(),
        "Accept: application/json".into(),
        "-w".into(),
        "\n___LAVA_MCP_STATUS___%{http_code}".into(),
    ];
    if let Some(b) = body {
        args.push("-H".into());
        args.push("Content-Type: application/json".into());
        args.push("--data".into());
        args.push(b.to_string());
    }
    args.push(url.to_string());
    args
}

/// Split curl's stdout (body + trailing status marker) into (status, body).
pub fn parse_curl_output(raw: &str) -> Option<(u16, String)> {
    let marker = "___LAVA_MCP_STATUS___";
    let idx = raw.rfind(marker)?;
    let status_str = raw[idx + marker.len()..].trim();
    let status: u16 = status_str.parse().ok()?;
    let mut body = &raw[..idx];
    body = body.strip_suffix('\n').unwrap_or(body);
    Some((status, body.to_string()))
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
    fn build_curl_args_includes_auth_header() {
        let args = build_curl_args("GET", "https://x/api/v0.2/jobs/", "secret-token", None);
        let joined = args.join(" ");
        assert!(joined.contains("Authorization: Token secret-token"));
        assert!(joined.contains("-X GET"));
    }

    #[test]
    fn build_curl_args_adds_json_body_and_content_type() {
        let body = serde_json::json!({"definition": "job: yaml"});
        let args = build_curl_args("POST", "https://x/api/v0.2/jobs/", "tok", Some(&body));
        let joined = args.join(" ");
        assert!(joined.contains("Content-Type: application/json"));
        assert!(joined.contains("definition"));
    }

    #[test]
    fn parse_curl_output_splits_body_and_status() {
        let raw = "{\"count\":0}\n___LAVA_MCP_STATUS___200";
        let (status, body) = parse_curl_output(raw).unwrap();
        assert_eq!(status, 200);
        assert_eq!(body, "{\"count\":0}");
    }

    #[test]
    fn parse_curl_output_handles_multiline_body() {
        let raw = "line1\nline2\n___LAVA_MCP_STATUS___404";
        let (status, body) = parse_curl_output(raw).unwrap();
        assert_eq!(status, 404);
        assert_eq!(body, "line1\nline2");
    }

    #[test]
    fn parse_curl_output_none_when_marker_missing() {
        assert!(parse_curl_output("no marker here").is_none());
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

    /// The one integration-style test: spins up a tiny real TCP server on
    /// loopback and drives LavaClient.do_request through the real `curl`
    /// binary against it, end to end.
    #[test]
    fn do_request_integration_via_real_curl() {
        use std::io::{Read, Write};
        use std::net::TcpListener;
        use std::thread;

        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let port = listener.local_addr().unwrap().port();

        let handle = thread::spawn(move || {
            let (mut stream, _) = listener.accept().unwrap();
            let mut buf = [0u8; 4096];
            let _ = stream.read(&mut buf);
            let body = b"{\"count\":1}";
            let response = format!(
                "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
                body.len()
            );
            stream.write_all(response.as_bytes()).unwrap();
            stream.write_all(body).unwrap();
        });

        let client = LavaClient::new(&format!("http://127.0.0.1:{}", port), "tok");
        let (status, body, err) = client.do_request("GET", "/jobs/", &[], None);
        handle.join().unwrap();

        assert!(err.is_none(), "unexpected error: {:?}", err);
        assert_eq!(status, 200);
        assert!(body.contains("count"));
    }
}
