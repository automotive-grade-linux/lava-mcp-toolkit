// SPDX-License-Identifier: Apache-2.0
// Copyright 2026 lava-toolkit contributors

// lava-mcp-server: MCP (Model Context Protocol) server, HTTP transport.
//
// Multi-tenant: each caller authenticates with its own MCP token (Bearer);
// the server maps that token to a LAVA user/token via `users.json` and uses
// those credentials for the backend call (which shells out to `curl`, see
// lava_client.cpp). LAVA tokens never reach the caller or the model.
//
// Env:
//   LAVA_MCP_USERS_FILE  path to JSON mapping file (default: ./users.json)
//   LAVA_MCP_ADDR        listen address, host:port (default: 127.0.0.1:8787)
//
// Build: make
// Test:  make test

#include <arpa/inet.h>
#include <netinet/in.h>
#include <sys/socket.h>
#include <unistd.h>

#include <cstdlib>
#include <cstring>
#include <iostream>
#include <sstream>
#include <string>
#include <thread>

#include "handler.hpp"
#include "http.hpp"
#include "users.hpp"

using namespace lava;

namespace {

// Reads one full HTTP request (headers + Content-Length body) off fd, routes
// it, and writes the response. Separated so it mirrors the structure used by
// the integration test.
void serve_one_connection(int conn_fd, const UserStore& store) {
    std::string buf;
    char chunk[4096];
    size_t header_end = std::string::npos;

    while (true) {
        ssize_t n = read(conn_fd, chunk, sizeof(chunk));
        if (n <= 0) {
            close(conn_fd);
            return;
        }
        buf.append(chunk, n);
        header_end = buf.find("\r\n\r\n");
        if (header_end != std::string::npos) break;
        if (buf.size() > 1'000'000) {
            close(conn_fd);
            return;
        }
    }

    std::string head = buf.substr(0, header_end);
    size_t content_length = 0;
    {
        std::istringstream hs(head);
        std::string line;
        while (std::getline(hs, line)) {
            if (!line.empty() && line.back() == '\r') line.pop_back();
            auto colon = line.find(':');
            if (colon == std::string::npos) continue;
            std::string key = line.substr(0, colon);
            for (auto& c : key) c = std::tolower((unsigned char)c);
            if (key == "content-length") {
                try {
                    content_length = std::stoul(line.substr(colon + 1));
                } catch (...) {
                }
            }
        }
    }

    size_t body_have = buf.size() - (header_end + 4);
    size_t remaining = content_length > body_have ? content_length - body_have : 0;
    while (remaining > 0) {
        ssize_t n = read(conn_fd, chunk, sizeof(chunk));
        if (n <= 0) break;
        size_t take = std::min((size_t)n, remaining);
        buf.append(chunk, take);
        remaining -= take;
    }

    auto parsed = parse_request(buf);
    std::string response;
    if (parsed.has_value()) {
        auto [status, content_type, body] = handle(store, *parsed);
        const char* reason = "Error";
        switch (status) {
            case 200: reason = "OK"; break;
            case 400: reason = "Bad Request"; break;
            case 401: reason = "Unauthorized"; break;
            case 404: reason = "Not Found"; break;
            case 405: reason = "Method Not Allowed"; break;
        }
        response = build_response(status, reason, content_type, body);
    } else {
        response = build_response(400, "Bad Request", "text/plain", "bad request");
    }

    ssize_t w = write(conn_fd, response.c_str(), response.size());
    (void)w;
    close(conn_fd);
}

}  // namespace

int main() {
    const char* users_file_env = std::getenv("LAVA_MCP_USERS_FILE");
    std::string users_file = users_file_env ? users_file_env : "users.json";

    UserStore* store_ptr = nullptr;
    try {
        store_ptr = new UserStore(users_file);
    } catch (const std::exception& e) {
        std::cerr << "lava-mcp-server: " << e.what() << "\n";
        return 1;
    }
    const UserStore& store = *store_ptr;

    const char* addr_env = std::getenv("LAVA_MCP_ADDR");
    std::string addr = addr_env ? addr_env : "127.0.0.1:8787";
    auto colon = addr.rfind(':');
    std::string host = colon == std::string::npos ? "127.0.0.1" : addr.substr(0, colon);
    int port = colon == std::string::npos ? 8787 : std::stoi(addr.substr(colon + 1));

    int server_fd = socket(AF_INET, SOCK_STREAM, 0);
    if (server_fd < 0) {
        std::cerr << "lava-mcp-server: socket() failed\n";
        return 1;
    }
    int opt = 1;
    setsockopt(server_fd, SOL_SOCKET, SO_REUSEADDR, &opt, sizeof(opt));

    sockaddr_in sa{};
    sa.sin_family = AF_INET;
    sa.sin_port = htons(port);
    if (inet_pton(AF_INET, host.c_str(), &sa.sin_addr) != 1) {
        std::cerr << "lava-mcp-server: invalid address " << host << "\n";
        return 1;
    }

    if (bind(server_fd, (sockaddr*)&sa, sizeof(sa)) != 0) {
        std::cerr << "lava-mcp-server: failed to bind " << addr << "\n";
        return 1;
    }
    if (listen(server_fd, 64) != 0) {
        std::cerr << "lava-mcp-server: listen() failed\n";
        return 1;
    }

    std::cerr << "lava-mcp-server listening on " << addr << " (users file: " << users_file << ")\n";

    while (true) {
        sockaddr_in client_addr{};
        socklen_t clen = sizeof(client_addr);
        int conn = accept(server_fd, (sockaddr*)&client_addr, &clen);
        if (conn < 0) continue;
        std::thread(serve_one_connection, conn, std::cref(store)).detach();
    }
}
