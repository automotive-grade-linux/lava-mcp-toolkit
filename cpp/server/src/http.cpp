// SPDX-License-Identifier: Apache-2.0
// Copyright 2026 lava-toolkit contributors

#include "http.hpp"

#include <algorithm>
#include <cctype>
#include <sstream>

namespace lava {

namespace {

std::string to_lower(std::string s) {
    std::transform(s.begin(), s.end(), s.begin(), [](unsigned char c) { return std::tolower(c); });
    return s;
}

std::string trim(const std::string& s) {
    size_t start = s.find_first_not_of(" \t");
    size_t end = s.find_last_not_of(" \t");
    if (start == std::string::npos) return "";
    return s.substr(start, end - start + 1);
}

}  // namespace

std::optional<HttpRequest> parse_request(const std::string& raw) {
    size_t sep = raw.find("\r\n\r\n");
    if (sep == std::string::npos) return std::nullopt;

    std::string head = raw.substr(0, sep);
    std::string body = raw.substr(sep + 4);

    std::istringstream head_stream(head);
    std::string request_line;
    if (!std::getline(head_stream, request_line)) return std::nullopt;
    if (!request_line.empty() && request_line.back() == '\r') request_line.pop_back();

    std::istringstream rl(request_line);
    std::string method, path, version;
    rl >> method >> path >> version;
    if (method.empty() || path.empty()) return std::nullopt;

    std::unordered_map<std::string, std::string> headers;
    std::string line;
    while (std::getline(head_stream, line)) {
        if (!line.empty() && line.back() == '\r') line.pop_back();
        auto colon = line.find(':');
        if (colon == std::string::npos) continue;
        std::string key = to_lower(trim(line.substr(0, colon)));
        std::string value = trim(line.substr(colon + 1));
        headers[key] = value;
    }

    return HttpRequest{method, path, headers, body};
}

std::optional<std::string> bearer_token(const std::optional<std::string>& auth_header) {
    if (!auth_header.has_value()) return std::nullopt;
    static const std::string prefix = "Bearer ";
    if (auth_header->rfind(prefix, 0) == 0) {
        std::string token = trim(auth_header->substr(prefix.size()));
        if (!token.empty()) return token;
    }
    return std::nullopt;
}

std::string build_response(int status, const std::string& reason, const std::string& content_type,
                            const std::string& body) {
    std::ostringstream oss;
    oss << "HTTP/1.1 " << status << " " << reason << "\r\n"
        << "Content-Type: " << content_type << "\r\n"
        << "Content-Length: " << body.size() << "\r\n"
        << "Connection: close\r\n\r\n"
        << body;
    return oss.str();
}

}  // namespace lava
