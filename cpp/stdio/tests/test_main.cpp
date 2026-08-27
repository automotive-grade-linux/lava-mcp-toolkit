// SPDX-License-Identifier: Apache-2.0
// Copyright 2026 lava-toolkit contributors

#include <sys/socket.h>
#include <netinet/in.h>
#include <unistd.h>

#include <cstring>
#include <thread>

#include "lava_client.hpp"
#include "minitest.hpp"
#include "rpc.hpp"
#include "tools.hpp"

using json = nlohmann::json;
using namespace lava;

// --- build_url ---

TEST(build_url_no_query) {
    std::string got = build_url("https://lava.example.org/", "jobs/", {});
    ASSERT_EQ(got, std::string("https://lava.example.org/api/v0.2/jobs/"));
}

TEST(build_url_trims_trailing_slashes) {
    std::string got = build_url("https://lava.example.org///", "/devices/", {});
    ASSERT_TRUE(got.rfind("https://lava.example.org/api/v0.2/devices/", 0) == 0);
}

TEST(build_url_drops_empty_query_values) {
    std::string got = build_url("https://lava.example.org", "/jobs/",
                                 {{"state", ""}, {"health", "Complete"}});
    ASSERT_TRUE(got.find("state=") == std::string::npos);
    ASSERT_CONTAINS(got, "health=Complete");
}

// --- build_curl_args ---

TEST(build_curl_args_includes_auth_header) {
    auto args = build_curl_args("GET", "https://x/api/v0.2/jobs/", "secret-token", std::nullopt);
    std::string joined;
    for (auto& a : args) joined += a + " ";
    ASSERT_CONTAINS(joined, "Authorization: Token secret-token");
    ASSERT_CONTAINS(joined, "-X GET");
}

TEST(build_curl_args_adds_json_body_and_content_type) {
    json body = {{"definition", "job: yaml"}};
    auto args = build_curl_args("POST", "https://x/api/v0.2/jobs/", "tok", body);
    std::string joined;
    for (auto& a : args) joined += a + " ";
    ASSERT_CONTAINS(joined, "Content-Type: application/json");
    ASSERT_CONTAINS(joined, "definition");
}

// --- parse_curl_output ---

TEST(parse_curl_output_splits_body_and_status) {
    auto parsed = parse_curl_output("{\"count\":0}\n___LAVA_MCP_STATUS___200");
    ASSERT_TRUE(parsed.has_value());
    ASSERT_EQ(parsed->first, 200);
    ASSERT_EQ(parsed->second, std::string("{\"count\":0}"));
}

TEST(parse_curl_output_handles_multiline_body) {
    auto parsed = parse_curl_output("line1\nline2\n___LAVA_MCP_STATUS___404");
    ASSERT_TRUE(parsed.has_value());
    ASSERT_EQ(parsed->first, 404);
    ASSERT_EQ(parsed->second, std::string("line1\nline2"));
}

TEST(parse_curl_output_none_when_marker_missing) {
    auto parsed = parse_curl_output("no marker here");
    ASSERT_FALSE(parsed.has_value());
}

// --- format_result ---

TEST(format_result_network_error) {
    auto [text, is_err] = format_result(0, "", std::string("boom"));
    ASSERT_TRUE(is_err);
    ASSERT_CONTAINS(text, "boom");
}

TEST(format_result_http_error_status) {
    auto [text, is_err] = format_result(404, "not found", std::nullopt);
    (void)text;
    ASSERT_TRUE(is_err);
}

TEST(format_result_http_success_status) {
    auto [text, is_err] = format_result(200, "{\"ok\":true}", std::nullopt);
    ASSERT_FALSE(is_err);
    ASSERT_CONTAINS(text, "HTTP 200");
}

// --- call_tool ---

TEST(call_tool_missing_required_arg) {
    LavaClient client("https://unused.invalid", "tok");
    auto [text, is_err] = call_tool(client, "lava_get_job", json::object());
    ASSERT_TRUE(is_err);
    ASSERT_CONTAINS(text, "job_id required");
}

TEST(call_tool_unknown_tool) {
    LavaClient client("https://unused.invalid", "tok");
    auto [text, is_err] = call_tool(client, "not_a_real_tool", json::object());
    ASSERT_TRUE(is_err);
    ASSERT_CONTAINS(text, "unknown tool");
}

TEST(call_tool_raw_request_rejects_bad_method) {
    LavaClient client("https://unused.invalid", "tok");
    json args = {{"method", "DELETE"}, {"path", "jobs/1/"}};
    auto [text, is_err] = call_tool(client, "lava_raw_request", args);
    (void)text;
    ASSERT_TRUE(is_err);
}

TEST(tool_list_has_expected_count_and_names) {
    json tools = tool_list();
    ASSERT_EQ(tools.size(), (size_t)8);
    bool found_submit = false, found_raw = false;
    for (auto& t : tools) {
        if (t["name"] == "lava_submit_job") found_submit = true;
        if (t["name"] == "lava_raw_request") found_raw = true;
    }
    ASSERT_TRUE(found_submit);
    ASSERT_TRUE(found_raw);
}

// --- handle_rpc ---

TEST(handle_rpc_initialize) {
    LavaClient client("https://unused.invalid", "tok");
    auto [result, err] = handle_rpc(client, "initialize", json::object());
    ASSERT_FALSE(err.has_value());
    ASSERT_EQ((*result)["protocolVersion"].get<std::string>(), std::string("2024-11-05"));
}

TEST(handle_rpc_tools_list_nonempty) {
    LavaClient client("https://unused.invalid", "tok");
    auto [result, err] = handle_rpc(client, "tools/list", json::object());
    ASSERT_FALSE(err.has_value());
    ASSERT_TRUE((*result)["tools"].size() > 0);
}

TEST(handle_rpc_unknown_method) {
    LavaClient client("https://unused.invalid", "tok");
    auto [result, err] = handle_rpc(client, "bogus/method", json::object());
    ASSERT_FALSE(result.has_value());
    ASSERT_EQ(err->code, -32601);
}

TEST(handle_rpc_tools_call_routes_to_call_tool) {
    LavaClient client("https://unused.invalid", "tok");
    json params = {{"name", "lava_get_job"}, {"arguments", json::object()}};
    auto [result, err] = handle_rpc(client, "tools/call", params);
    ASSERT_FALSE(err.has_value());
    ASSERT_TRUE((*result)["isError"].get<bool>());  // missing job_id
}

// --- integration test: real TCP server on loopback, driven through real curl ---

TEST(do_request_integration_via_real_curl) {
    int server_fd = socket(AF_INET, SOCK_STREAM, 0);
    ASSERT_TRUE(server_fd >= 0);

    sockaddr_in addr{};
    addr.sin_family = AF_INET;
    addr.sin_addr.s_addr = htonl(INADDR_LOOPBACK);
    addr.sin_port = 0;  // ephemeral

    ASSERT_TRUE(bind(server_fd, (sockaddr*)&addr, sizeof(addr)) == 0);
    socklen_t alen = sizeof(addr);
    getsockname(server_fd, (sockaddr*)&addr, &alen);
    int port = ntohs(addr.sin_port);
    ASSERT_TRUE(listen(server_fd, 1) == 0);

    std::thread server_thread([server_fd]() {
        sockaddr_in client_addr{};
        socklen_t clen = sizeof(client_addr);
        int conn = accept(server_fd, (sockaddr*)&client_addr, &clen);
        if (conn < 0) return;
        char buf[4096];
        ssize_t n = read(conn, buf, sizeof(buf));  // drain request, ignore contents
        (void)n;
        std::string body = "{\"count\":1}";
        std::string response =
            "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: " +
            std::to_string(body.size()) + "\r\nConnection: close\r\n\r\n" + body;
        ssize_t w = write(conn, response.c_str(), response.size());
        (void)w;
        close(conn);
    });

    LavaClient client("http://127.0.0.1:" + std::to_string(port), "tok");
    auto result = client.do_request("GET", "/jobs/");

    server_thread.join();
    close(server_fd);

    ASSERT_FALSE(result.error.has_value());
    ASSERT_EQ(result.status, 200);
    ASSERT_CONTAINS(result.body, "count");
}

int main() { return minitest::run_all(); }
