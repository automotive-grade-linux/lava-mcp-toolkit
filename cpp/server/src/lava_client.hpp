// SPDX-License-Identifier: Apache-2.0
// Copyright 2026 lava-toolkit contributors

// LAVA REST API client. Shells out to the system `curl` binary rather than
// linking libcurl/OpenSSL directly, to keep the build dependency surface to
// "a compiler + nlohmann-json" -- curl is also documented as a first-class
// access method in ../../lava-skill.md, so this is consistent, not a
// shortcut. build_url / build_curl_args / parse_curl_output are pure
// functions, independently unit-tested without ever invoking curl.
#pragma once

#include <nlohmann/json.hpp>
#include <optional>
#include <string>
#include <vector>

using json = nlohmann::json;

namespace lava {

struct QueryParam {
    std::string key;
    std::string value;
};

std::string url_encode(const std::string& s);

std::string build_url(const std::string& base_url, const std::string& path,
                       const std::vector<QueryParam>& query);

std::vector<std::string> build_curl_args(const std::string& method, const std::string& url,
                                          const std::string& token,
                                          const std::optional<json>& body);

// Returns {status, body} or std::nullopt if the marker wasn't found.
std::optional<std::pair<int, std::string>> parse_curl_output(const std::string& raw);

// (text-for-model, is_error)
std::pair<std::string, bool> format_result(int status, const std::string& body,
                                            const std::optional<std::string>& err);

struct HttpResult {
    int status = 0;
    std::string body;
    std::optional<std::string> error;
};

class LavaClient {
public:
    LavaClient(std::string base_url, std::string token);

    std::string build_url(const std::string& path, const std::vector<QueryParam>& query) const;

    // Runs curl as a subprocess (via popen) and returns the outcome.
    HttpResult do_request(const std::string& method, const std::string& path,
                           const std::vector<QueryParam>& query = {},
                           const std::optional<json>& body = std::nullopt) const;

private:
    std::string base_url_;
    std::string token_;
};

// Runs an argv (no shell interpolation) via fork/exec and captures stdout.
// Exposed so tests can exercise it directly if needed; LavaClient uses it
// internally.
std::string run_argv_capture_stdout(const std::vector<std::string>& argv, bool* ok);

}  // namespace lava
