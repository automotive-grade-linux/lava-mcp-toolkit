// SPDX-License-Identifier: Apache-2.0
// Copyright 2026 lava-toolkit contributors

// MCP-token -> LAVA-identity mapping, loaded from a JSON file.
#pragma once

#include <nlohmann/json.hpp>
#include <mutex>
#include <optional>
#include <string>
#include <unordered_map>

using json = nlohmann::json;

namespace lava {

struct UserMapping {
    std::string name;
    std::string lava_url;
    std::string lava_token;
};

// Validate and index raw JSON mapping-file contents by mcp_token. Pure
// function (no file I/O) so validation rules are directly unit-testable.
// Throws std::runtime_error on malformed/incomplete input.
std::unordered_map<std::string, UserMapping> parse_user_mappings(const std::string& raw);

class UserStore {
public:
    // Loads immediately; throws std::runtime_error on missing/malformed file.
    explicit UserStore(std::string path);

    // Re-loads (or reloads) the mapping file from disk. Throws on error.
    void reload();

    std::optional<UserMapping> lookup(const std::string& mcp_token) const;

    static UserStore load(const std::string& path);

private:
    std::string path_;
    mutable std::mutex mu_;
    std::unordered_map<std::string, UserMapping> by_token_;
};

}  // namespace lava
