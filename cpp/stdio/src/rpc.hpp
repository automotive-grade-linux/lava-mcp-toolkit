// SPDX-License-Identifier: Apache-2.0
// Copyright 2026 lava-toolkit contributors

#pragma once

#include <nlohmann/json.hpp>
#include <optional>
#include <string>

#include "lava_client.hpp"

using json = nlohmann::json;

namespace lava {

constexpr const char* kServerName = "lava-mcp-stdio";
constexpr const char* kServerVersion = "0.1.0";

struct RpcError {
    int code;
    std::string message;
};

// Dispatch one already-parsed JSON-RPC request. Returns (result, error);
// exactly one of the two is engaged.
std::pair<std::optional<json>, std::optional<RpcError>> handle_rpc(const LavaClient& client,
                                                                     const std::string& method,
                                                                     const json& params);

}  // namespace lava
