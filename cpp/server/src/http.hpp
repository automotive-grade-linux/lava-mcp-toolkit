// SPDX-License-Identifier: Apache-2.0
// Copyright 2026 lava-toolkit contributors

// Minimal, dependency-free HTTP/1.1 request parsing and response building.
// No chunked transfer-encoding, no keep-alive pipelining, no HTTPS -- run
// this behind a reverse proxy for TLS. Good enough for a JSON-RPC-over-POST
// MCP transport.
#pragma once

#include <optional>
#include <string>
#include <unordered_map>

namespace lava {

struct HttpRequest {
    std::string method;
    std::string path;
    std::unordered_map<std::string, std::string> headers;  // lowercased keys
    std::string body;
};

// Parse a complete raw HTTP/1.1 request (request line + headers + CRLFCRLF +
// body, body length assumed to already match Content-Length). Pure, no I/O.
std::optional<HttpRequest> parse_request(const std::string& raw);

// Extract a bearer token from an Authorization header value. Pure.
std::optional<std::string> bearer_token(const std::optional<std::string>& auth_header);

// Build a full HTTP/1.1 response.
std::string build_response(int status, const std::string& reason, const std::string& content_type,
                            const std::string& body);

}  // namespace lava
