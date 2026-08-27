// SPDX-License-Identifier: Apache-2.0
// Copyright 2026 lava-toolkit contributors

#include "handler.hpp"

#include "rpc.hpp"

namespace lava {

std::tuple<int, std::string, std::string> handle(const UserStore& store, const HttpRequest& req) {
    if (req.path == "/healthz") {
        return {200, "text/plain", "ok"};
    }
    if (req.path != "/mcp") {
        return {404, "text/plain", "not found"};
    }
    if (req.method != "POST") {
        return {405, "text/plain", "method not allowed"};
    }

    std::optional<std::string> auth_header;
    auto it = req.headers.find("authorization");
    if (it != req.headers.end()) auth_header = it->second;

    auto token = bearer_token(auth_header);
    if (!token.has_value()) {
        return {401, "text/plain", "missing bearer token"};
    }

    auto user = store.lookup(*token);
    if (!user.has_value()) {
        return {401, "text/plain", "invalid token"};
    }

    json parsed;
    try {
        parsed = json::parse(req.body);
    } catch (...) {
        return {400, "text/plain", "invalid json-rpc"};
    }

    std::string method = parsed.value("method", "");
    json params = parsed.contains("params") ? parsed["params"] : json::object();
    json id = parsed.contains("id") ? parsed["id"] : json();

    auto [result, err] = handle_rpc(*user, method, params);

    json resp = {{"jsonrpc", "2.0"}, {"id", id}};
    if (err.has_value()) {
        resp["error"] = {{"code", err->code}, {"message", err->message}};
    } else {
        resp["result"] = result.value_or(json::object());
    }

    return {200, "application/json", resp.dump()};
}

}  // namespace lava
