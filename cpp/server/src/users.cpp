// SPDX-License-Identifier: Apache-2.0
// Copyright 2026 lava-toolkit contributors

#include "users.hpp"

#include <fstream>
#include <sstream>
#include <stdexcept>

namespace lava {

std::unordered_map<std::string, UserMapping> parse_user_mappings(const std::string& raw) {
    json entries;
    try {
        entries = json::parse(raw);
    } catch (const std::exception& e) {
        throw std::runtime_error(std::string("invalid JSON: ") + e.what());
    }

    std::unordered_map<std::string, UserMapping> by_token;
    for (auto& e : entries) {
        std::string token = e.value("mcp_token", "");
        std::string name = e.value("name", "");
        std::string lava_url = e.value("lava_url", "");
        std::string lava_token = e.value("lava_token", "");
        if (token.empty() || lava_url.empty() || lava_token.empty()) {
            throw std::runtime_error("entry \"" + name + "\" missing mcp_token/lava_url/lava_token");
        }
        by_token[token] = UserMapping{name, lava_url, lava_token};
    }
    return by_token;
}

UserStore::UserStore(std::string path) : path_(std::move(path)) {
    reload();
}

void UserStore::reload() {
    std::ifstream f(path_);
    if (!f.is_open()) {
        throw std::runtime_error("reading users file " + path_ + ": could not open");
    }
    std::ostringstream ss;
    ss << f.rdbuf();
    auto m = parse_user_mappings(ss.str());

    std::lock_guard<std::mutex> lock(mu_);
    by_token_ = std::move(m);
}

std::optional<UserMapping> UserStore::lookup(const std::string& mcp_token) const {
    std::lock_guard<std::mutex> lock(mu_);
    auto it = by_token_.find(mcp_token);
    if (it == by_token_.end()) return std::nullopt;
    return it->second;
}

UserStore UserStore::load(const std::string& path) {
    // Direct prvalue construction of the return type -> guaranteed copy
    // elision under C++17, so this works despite UserStore holding a
    // non-movable std::mutex.
    return UserStore(path);
}

}  // namespace lava
