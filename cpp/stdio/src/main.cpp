// SPDX-License-Identifier: Apache-2.0
// Copyright 2026 lava-toolkit contributors

// lava-mcp-stdio: MCP (Model Context Protocol) server, stdio transport.
//
// Single identity per process: one LAVA user/token, taken from the
// environment. The OS process boundary is the auth boundary. For multiple
// independent MCP users mapped to possibly-different LAVA users behind one
// shared, network-reachable server, use the sibling `server` variant.
//
// Env:
//   LAVA_URL    e.g. https://lava.automotivelinux.org   (required)
//   LAVA_TOKEN  API token created in the LAVA web UI     (required)
//
// Requires the `curl` binary on PATH (used for outbound LAVA API calls).
//
// Build: make
// Test:  make test

#include <cstdlib>
#include <iostream>
#include <string>

#include "lava_client.hpp"
#include "rpc.hpp"

using json = nlohmann::json;

int main() {
    const char* base_env = std::getenv("LAVA_URL");
    const char* token_env = std::getenv("LAVA_TOKEN");
    if (!base_env || !token_env || std::string(base_env).empty() || std::string(token_env).empty()) {
        std::cerr << "lava-mcp-stdio: LAVA_URL and LAVA_TOKEN must be set in the environment\n";
        return 1;
    }

    lava::LavaClient client(base_env, token_env);

    std::string line;
    while (std::getline(std::cin, line)) {
        // trim
        while (!line.empty() && (line.back() == '\r' || line.back() == '\n')) line.pop_back();
        if (line.empty()) continue;

        json req;
        try {
            req = json::parse(line);
        } catch (...) {
            continue;
        }

        std::string method = req.value("method", "");
        if (method == "notifications/initialized") continue;  // no response
        if (!req.contains("id")) continue;                    // any other notification

        json id = req["id"];
        json params = req.contains("params") ? req["params"] : json::object();

        auto [result, err] = lava::handle_rpc(client, method, params);

        json resp = {{"jsonrpc", "2.0"}, {"id", id}};
        if (err.has_value()) {
            resp["error"] = {{"code", err->code}, {"message", err->message}};
        } else {
            resp["result"] = result.value_or(json::object());
        }

        std::cout << resp.dump() << "\n";
        std::cout.flush();
    }

    return 0;
}
