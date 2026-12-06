// SPDX-License-Identifier: Apache-2.0
// Copyright 2026 lava-toolkit contributors

#include "rpc.hpp"

#include "lava_client.hpp"
#include "tools.hpp"

namespace lava {

json server_tool_list() {
    json whoami = {
        {"name", "lava_whoami"},
        {"description", "Return the LAVA identity (name and instance URL, never the token) that this caller's MCP token is mapped to."},
        {"inputSchema", {{"type", "object"}, {"properties", json::object()}}},
    };
    json tools = json::array({whoami});
    for (auto& t : tool_list()) tools.push_back(t);
    return tools;
}

std::pair<std::string, bool> call_tool_as_user(const UserMapping& user, const std::string& name,
                                                const json& args) {
    if (name == "lava_whoami") {
        json payload = {{"mcp_name", user.name}, {"lava_url", user.lava_url}};
        return {payload.dump(), false};
    }
    LavaClient client(user.lava_url, user.lava_token);
    return call_tool(client, name, args);
}

std::pair<std::optional<json>, std::optional<RpcError>> handle_rpc(const UserMapping& user,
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
        json result = {{"tools", server_tool_list()}};
        return {result, std::nullopt};
    }

    if (method == "tools/call") {
        std::string name = params.value("name", "");
        json arguments = params.contains("arguments") ? params["arguments"] : json::object();
        auto [text, is_error] = call_tool_as_user(user, name, arguments);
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
