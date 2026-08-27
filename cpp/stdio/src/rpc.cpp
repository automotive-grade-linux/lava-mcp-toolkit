// SPDX-License-Identifier: Apache-2.0
// Copyright 2026 lava-toolkit contributors

#include "rpc.hpp"

#include "tools.hpp"

namespace lava {

std::pair<std::optional<json>, std::optional<RpcError>> handle_rpc(const LavaClient& client,
                                                                     const std::string& method,
                                                                     const json& params) {
    if (method == "initialize") {
        json result = {
            {"protocolVersion", "2024-11-05"},
            {"capabilities", {{"tools", json::object()}}},
            {"serverInfo", {{"name", kServerName}, {"version", kServerVersion}}},
        };
        return {result, std::nullopt};
    }

    if (method == "tools/list") {
        json result = {{"tools", tool_list()}};
        return {result, std::nullopt};
    }

    if (method == "tools/call") {
        std::string name = params.value("name", "");
        json arguments = params.contains("arguments") ? params["arguments"] : json::object();
        auto [text, is_error] = call_tool(client, name, arguments);
        json result = {
            {"content", json::array({{{"type", "text"}, {"text", text}}})},
            {"isError", is_error},
        };
        return {result, std::nullopt};
    }

    if (method == "ping") {
        return {json::object(), std::nullopt};
    }

    return {std::nullopt, RpcError{-32601, "method not found: " + method}};
}

}  // namespace lava
