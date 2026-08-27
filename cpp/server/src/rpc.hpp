// SPDX-License-Identifier: Apache-2.0
// Copyright 2026 lava-toolkit contributors

#pragma once

#include <nlohmann/json.hpp>
#include <optional>
#include <string>

#include "users.hpp"

using json = nlohmann::json;

namespace lava {

constexpr const char* kServerName = "lava-mcp-server";
constexpr const char* kServerVersion = "0.1.0";

struct RpcError {
    int code;
    std::string message;
};

json server_tool_list();

// Adds the identity-aware lava_whoami tool on top of the shared dispatch.
std::pair<std::string, bool> call_tool_as_user(const UserMapping& user, const std::string& name,
                                                const json& args);

std::pair<std::optional<json>, std::optional<RpcError>> handle_rpc(const UserMapping& user,
                                                                     const std::string& method,
                                                                     const json& params);

}  // namespace lava
