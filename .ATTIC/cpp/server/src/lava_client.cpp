// SPDX-License-Identifier: Apache-2.0
// Copyright 2026 lava-toolkit contributors

#include "lava_client.hpp"

#include <sys/wait.h>
#include <unistd.h>

#include <array>
#include <cstdio>
#include <cstring>
#include <sstream>

namespace lava {

std::string url_encode(const std::string& s) {
    std::ostringstream out;
    for (unsigned char c : s) {
        if (isalnum(c) || c == '-' || c == '_' || c == '.' || c == '~') {
            out << c;
        } else {
            out << '%' << std::uppercase << std::hex << (int)c << std::nouppercase << std::dec;
        }
    }
    return out.str();
}

std::string build_url(const std::string& base_url, const std::string& path,
                       const std::vector<QueryParam>& query) {
    std::string base = base_url;
    while (!base.empty() && base.back() == '/') base.pop_back();

    std::string p = path;
    if (p.empty() || p.front() != '/') p = "/" + p;

    std::string url = base + "/api/v0.2" + p;

    std::vector<std::string> pairs;
    for (const auto& q : query) {
        if (!q.value.empty()) {
            pairs.push_back(url_encode(q.key) + "=" + url_encode(q.value));
        }
    }
    if (!pairs.empty()) {
        url += "?";
        for (size_t i = 0; i < pairs.size(); i++) {
            if (i > 0) url += "&";
            url += pairs[i];
        }
    }
    return url;
}

std::vector<std::string> build_curl_args(const std::string& method, const std::string& url,
                                          const std::string& token,
                                          const std::optional<json>& body) {
    std::vector<std::string> args = {
        "curl", "-s", "-X", method,
        "-H", "Authorization: Token " + token,
        "-H", "Accept: application/json",
        "-w", "\n___LAVA_MCP_STATUS___%{http_code}",
    };
    if (body.has_value()) {
        args.push_back("-H");
        args.push_back("Content-Type: application/json");
        args.push_back("--data");
        args.push_back(body->dump());
    }
    args.push_back(url);
    return args;
}

std::optional<std::pair<int, std::string>> parse_curl_output(const std::string& raw) {
    static const std::string marker = "___LAVA_MCP_STATUS___";
    auto idx = raw.rfind(marker);
    if (idx == std::string::npos) return std::nullopt;

    std::string status_str = raw.substr(idx + marker.size());
    // trim whitespace
    while (!status_str.empty() && isspace((unsigned char)status_str.back())) status_str.pop_back();
    while (!status_str.empty() && isspace((unsigned char)status_str.front())) status_str.erase(0, 1);

    int status = 0;
    try {
        status = std::stoi(status_str);
    } catch (...) {
        return std::nullopt;
    }

    std::string body = raw.substr(0, idx);
    if (!body.empty() && body.back() == '\n') body.pop_back();
    return std::make_pair(status, body);
}

std::pair<std::string, bool> format_result(int status, const std::string& body,
                                            const std::optional<std::string>& err) {
    if (err.has_value()) {
        return {"request error: " + *err, true};
    }
    std::ostringstream oss;
    oss << "HTTP " << status << "\n" << body;
    return {oss.str(), status >= 400};
}

// fork/exec argv directly (no shell), capture stdout via a pipe.
std::string run_argv_capture_stdout(const std::vector<std::string>& argv, bool* ok) {
    int pipefd[2];
    if (pipe(pipefd) != 0) {
        if (ok) *ok = false;
        return "";
    }

    pid_t pid = fork();
    if (pid < 0) {
        if (ok) *ok = false;
        close(pipefd[0]);
        close(pipefd[1]);
        return "";
    }

    if (pid == 0) {
        // child
        close(pipefd[0]);
        dup2(pipefd[1], STDOUT_FILENO);
        close(pipefd[1]);

        std::vector<char*> cargv;
        cargv.reserve(argv.size() + 1);
        for (auto& s : argv) cargv.push_back(const_cast<char*>(s.c_str()));
        cargv.push_back(nullptr);

        execvp(cargv[0], cargv.data());
        _exit(127);  // execvp failed
    }

    // parent
    close(pipefd[1]);
    std::string output;
    std::array<char, 4096> buf;
    ssize_t n;
    while ((n = read(pipefd[0], buf.data(), buf.size())) > 0) {
        output.append(buf.data(), n);
    }
    close(pipefd[0]);

    int status = 0;
    waitpid(pid, &status, 0);
    if (ok) *ok = WIFEXITED(status) && WEXITSTATUS(status) == 0;
    return output;
}

LavaClient::LavaClient(std::string base_url, std::string token)
    : base_url_(std::move(base_url)), token_(std::move(token)) {
    while (!base_url_.empty() && base_url_.back() == '/') base_url_.pop_back();
}

std::string LavaClient::build_url(const std::string& path, const std::vector<QueryParam>& query) const {
    return lava::build_url(base_url_, path, query);
}

HttpResult LavaClient::do_request(const std::string& method, const std::string& path,
                                   const std::vector<QueryParam>& query,
                                   const std::optional<json>& body) const {
    std::string url = build_url(path, query);
    auto args = build_curl_args(method, url, token_, body);

    bool ok = false;
    std::string raw = run_argv_capture_stdout(args, &ok);

    if (!ok) {
        return {0, "", "curl exec failed"};
    }
    auto parsed = parse_curl_output(raw);
    if (!parsed.has_value()) {
        return {0, "", "could not parse curl output"};
    }
    return {parsed->first, parsed->second, std::nullopt};
}

}  // namespace lava
