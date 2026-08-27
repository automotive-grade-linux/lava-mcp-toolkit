// SPDX-License-Identifier: Apache-2.0
// Copyright 2026 lava-toolkit contributors

#include <arpa/inet.h>
#include <netinet/in.h>
#include <sys/socket.h>
#include <unistd.h>

#include <cstdio>
#include <fstream>
#include <thread>

#include "handler.hpp"
#include "http.hpp"
#include "minitest.hpp"
#include "rpc.hpp"
#include "users.hpp"

using json = nlohmann::json;
using namespace lava;

// --- parse_user_mappings ---

TEST(parse_user_mappings_valid_multi_user) {
    std::string raw = R"([
        {"mcp_token":"tok-u1","name":"MCPUser1","lava_url":"https://lava.example.org","lava_token":"L1"},
        {"mcp_token":"tok-u2","name":"MCPUser2","lava_url":"https://lava.example.org","lava_token":"L1"},
        {"mcp_token":"tok-u3","name":"MCPUser3","lava_url":"https://lava.example.org","lava_token":"L2"}
    ])";
    auto m = parse_user_mappings(raw);
    ASSERT_EQ(m.size(), (size_t)3);
    ASSERT_EQ(m["tok-u1"].lava_token, m["tok-u2"].lava_token);
    ASSERT_TRUE(m["tok-u3"].lava_token != m["tok-u1"].lava_token);
}

TEST(parse_user_mappings_rejects_missing_fields) {
    bool threw = false;
    try {
        parse_user_mappings(R"([{"mcp_token":"tok","name":"X"}])");
    } catch (const std::exception&) {
        threw = true;
    }
    ASSERT_TRUE(threw);
}

TEST(parse_user_mappings_rejects_invalid_json) {
    bool threw = false;
    try {
        parse_user_mappings("not json");
    } catch (const std::exception&) {
        threw = true;
    }
    ASSERT_TRUE(threw);
}

// --- UserStore ---

static std::string write_temp_users_file(const std::string& contents) {
    std::string path = "/tmp/lava_mcp_cpp_users_" + std::to_string(getpid()) + ".json";
    std::ofstream f(path);
    f << contents;
    f.close();
    return path;
}

TEST(user_store_load_and_lookup) {
    std::string path = write_temp_users_file(
        R"([{"mcp_token":"abc","name":"Test","lava_url":"https://x","lava_token":"y"}])");
    UserStore store = UserStore::load(path);
    auto u = store.lookup("abc");
    ASSERT_TRUE(u.has_value());
    ASSERT_EQ(u->name, std::string("Test"));
    ASSERT_FALSE(store.lookup("missing").has_value());
    std::remove(path.c_str());
}

// --- http parsing ---

TEST(parse_request_basic_get) {
    auto req = parse_request("GET /healthz HTTP/1.1\r\nHost: x\r\n\r\n");
    ASSERT_TRUE(req.has_value());
    ASSERT_EQ(req->method, std::string("GET"));
    ASSERT_EQ(req->path, std::string("/healthz"));
}

TEST(parse_request_post_with_body_and_auth_header) {
    auto req = parse_request(
        "POST /mcp HTTP/1.1\r\nAuthorization: Bearer abc123\r\nContent-Length: 13\r\n\r\n{\"jsonrpc\":1}");
    ASSERT_TRUE(req.has_value());
    ASSERT_EQ(req->headers["authorization"], std::string("Bearer abc123"));
    ASSERT_EQ(req->body, std::string("{\"jsonrpc\":1}"));
}

TEST(parse_request_none_when_no_terminator) {
    auto req = parse_request("GET / HTTP/1.1");
    ASSERT_FALSE(req.has_value());
}

TEST(bearer_token_valid) {
    auto t = bearer_token(std::string("Bearer abc"));
    ASSERT_TRUE(t.has_value());
    ASSERT_EQ(*t, std::string("abc"));
}

TEST(bearer_token_missing_prefix) {
    ASSERT_FALSE(bearer_token(std::string("abc")).has_value());
}

TEST(bearer_token_none_header) {
    ASSERT_FALSE(bearer_token(std::nullopt).has_value());
}

// --- call_tool_as_user / handle_rpc ---

TEST(whoami_never_leaks_token) {
    UserMapping u{"MCPUser1", "https://lava.example.org", "super-secret"};
    auto [text, is_err] = call_tool_as_user(u, "lava_whoami", json::object());
    ASSERT_FALSE(is_err);
    ASSERT_TRUE(text.find("super-secret") == std::string::npos);
    ASSERT_CONTAINS(text, "MCPUser1");
}

TEST(tools_list_includes_whoami) {
    UserMapping u{"X", "https://unused.invalid", "t"};
    auto [result, err] = handle_rpc(u, "tools/list", json::object());
    ASSERT_FALSE(err.has_value());
    bool found = false;
    for (auto& t : (*result)["tools"]) {
        if (t["name"] == "lava_whoami") found = true;
    }
    ASSERT_TRUE(found);
}

// --- handler (pure, no sockets) ---

TEST(handler_healthz_ok_without_auth) {
    std::string path = write_temp_users_file("[]");
    UserStore store = UserStore::load(path);
    HttpRequest req{"GET", "/healthz", {}, ""};
    auto [status, ct, body] = handle(store, req);
    (void)ct;
    ASSERT_EQ(status, 200);
    ASSERT_EQ(body, std::string("ok"));
    std::remove(path.c_str());
}

TEST(handler_missing_token_rejected) {
    std::string path = write_temp_users_file("[]");
    UserStore store = UserStore::load(path);
    HttpRequest req{"POST", "/mcp", {}, "{}"};
    auto [status, ct, body] = handle(store, req);
    (void)ct;
    (void)body;
    ASSERT_EQ(status, 401);
    std::remove(path.c_str());
}

TEST(handler_valid_token_routes_to_correct_lava_user) {
    std::string path = write_temp_users_file(R"([
        {"mcp_token":"tok-u1","name":"MCPUser1","lava_url":"https://a.invalid","lava_token":"L1"},
        {"mcp_token":"tok-u3","name":"MCPUser3","lava_url":"https://b.invalid","lava_token":"L2"}
    ])");
    UserStore store = UserStore::load(path);

    json body_json = {{"jsonrpc", "2.0"}, {"id", 1}, {"method", "tools/call"},
                       {"params", {{"name", "lava_whoami"}, {"arguments", json::object()}}}};
    std::string body_str = body_json.dump();

    for (auto [tok, want] : {std::pair<std::string, std::string>{"tok-u1", "a.invalid"},
                              std::pair<std::string, std::string>{"tok-u3", "b.invalid"}}) {
        HttpRequest req{"POST", "/mcp", {{"authorization", "Bearer " + tok}}, body_str};
        auto [status, ct, resp_body] = handle(store, req);
        (void)ct;
        ASSERT_EQ(status, 200);
        ASSERT_CONTAINS(resp_body, want);
    }
    std::remove(path.c_str());
}

// --- integration test: real socket end to end ---

TEST(end_to_end_socket_auth_and_routing) {
    std::string path = write_temp_users_file(R"([
        {"mcp_token":"tok-u1","name":"MCPUser1","lava_url":"https://a.invalid","lava_token":"L1"}
    ])");
    UserStore store = UserStore::load(path);

    int server_fd = socket(AF_INET, SOCK_STREAM, 0);
    ASSERT_TRUE(server_fd >= 0);
    sockaddr_in addr{};
    addr.sin_family = AF_INET;
    addr.sin_addr.s_addr = htonl(INADDR_LOOPBACK);
    addr.sin_port = 0;
    ASSERT_TRUE(bind(server_fd, (sockaddr*)&addr, sizeof(addr)) == 0);
    socklen_t alen = sizeof(addr);
    getsockname(server_fd, (sockaddr*)&addr, &alen);
    int port = ntohs(addr.sin_port);
    ASSERT_TRUE(listen(server_fd, 1) == 0);

    std::thread server_thread([server_fd, &store]() {
        sockaddr_in caddr{};
        socklen_t clen = sizeof(caddr);
        int conn = accept(server_fd, (sockaddr*)&caddr, &clen);
        if (conn < 0) return;
        char buf[4096];
        ssize_t n = read(conn, buf, sizeof(buf));
        std::string raw(buf, n > 0 ? n : 0);
        auto parsed = parse_request(raw);
        std::string response;
        if (parsed.has_value()) {
            auto [status, ct, body] = handle(store, *parsed);
            response = build_response(status, status == 401 ? "Unauthorized" : "OK", ct, body);
        } else {
            response = build_response(400, "Bad Request", "text/plain", "bad");
        }
        ssize_t w = write(conn, response.c_str(), response.size());
        (void)w;
        close(conn);
    });

    // client: connect, send request without auth, expect 401
    {
        int cfd = socket(AF_INET, SOCK_STREAM, 0);
        sockaddr_in caddr{};
        caddr.sin_family = AF_INET;
        caddr.sin_port = htons(port);
        inet_pton(AF_INET, "127.0.0.1", &caddr.sin_addr);
        ASSERT_TRUE(connect(cfd, (sockaddr*)&caddr, sizeof(caddr)) == 0);
        std::string req = "POST /mcp HTTP/1.1\r\nContent-Length: 2\r\n\r\n{}";
        ssize_t w = write(cfd, req.c_str(), req.size());
        (void)w;
        char rbuf[4096];
        ssize_t n = read(cfd, rbuf, sizeof(rbuf));
        std::string resp(rbuf, n > 0 ? n : 0);
        ASSERT_CONTAINS(resp, "401");
        close(cfd);
    }

    server_thread.join();
    close(server_fd);
    std::remove(path.c_str());
}

int main() { return minitest::run_all(); }
