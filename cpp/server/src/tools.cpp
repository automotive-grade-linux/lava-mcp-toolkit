// SPDX-License-Identifier: Apache-2.0
// Copyright 2026 lava-toolkit contributors

#include "tools.hpp"

#include <algorithm>
#include <cctype>

namespace lava {

namespace {

std::string arg_str(const json& args, const std::string& key) {
    if (args.contains(key) && args[key].is_string()) {
        return args[key].get<std::string>();
    }
    return "";
}

std::string to_upper(std::string s) {
    std::transform(s.begin(), s.end(), s.begin(), [](unsigned char c) { return std::toupper(c); });
    return s;
}

}  // namespace

json tool_list() {
    return json::array({
        {{"name", "lava_list_jobs"},
         {"description", "List LAVA test jobs. Optional filters: state, health, device_type, submitter, ordering, limit, offset."},
         {"inputSchema", {
             {"type", "object"},
             {"properties", {
                 {"state", {{"type", "string"}, {"description", "Submitted|Scheduling|Scheduled|Running|Canceling|Finished"}}},
                 {"health", {{"type", "string"}, {"description", "Unknown|Complete|Incomplete|Canceled"}}},
                 {"device_type", {{"type", "string"}, {"description", "device type name"}}},
                 {"submitter", {{"type", "string"}, {"description", "username"}}},
                 {"ordering", {{"type", "string"}, {"description", "e.g. -submit_time"}}},
                 {"limit", {{"type", "string"}, {"description", "page size"}}},
                 {"offset", {{"type", "string"}, {"description", "page offset"}}},
             }},
         }}},
        {{"name", "lava_get_job"},
         {"description", "Get details of a single LAVA job by id."},
         {"inputSchema", {
             {"type", "object"},
             {"properties", {{"job_id", {{"type", "string"}, {"description", "job id"}}}}},
             {"required", json::array({"job_id"})},
         }}},
        {{"name", "lava_job_logs"},
         {"description", "Fetch log lines for a job, optionally starting at a given line offset."},
         {"inputSchema", {
             {"type", "object"},
             {"properties", {
                 {"job_id", {{"type", "string"}, {"description", "job id"}}},
                 {"start", {{"type", "string"}, {"description", "line offset to start from, default 0"}}},
             }},
             {"required", json::array({"job_id"})},
         }}},
        {{"name", "lava_submit_job"},
         {"description", "Submit a new LAVA job. definition must be a complete LAVA job YAML string."},
         {"inputSchema", {
             {"type", "object"},
             {"properties", {{"definition", {{"type", "string"}, {"description", "full job definition YAML"}}}}},
             {"required", json::array({"definition"})},
         }}},
        {{"name", "lava_cancel_job"},
         {"description", "Cancel a running or queued LAVA job."},
         {"inputSchema", {
             {"type", "object"},
             {"properties", {{"job_id", {{"type", "string"}, {"description", "job id"}}}}},
             {"required", json::array({"job_id"})},
         }}},
        {{"name", "lava_list_devices"},
         {"description", "List LAVA devices. Optional filters: device_type, health, state."},
         {"inputSchema", {
             {"type", "object"},
             {"properties", {
                 {"device_type", {{"type", "string"}, {"description", "device type name"}}},
                 {"health", {{"type", "string"}, {"description", "Good|Unknown|Looping|Bad|Maintenance|Retired"}}},
                 {"state", {{"type", "string"}, {"description", "Idle|Reserved|Running"}}},
             }},
         }}},
        {{"name", "lava_get_device"},
         {"description", "Get details of a single device by hostname."},
         {"inputSchema", {
             {"type", "object"},
             {"properties", {{"hostname", {{"type", "string"}, {"description", "device hostname"}}}}},
             {"required", json::array({"hostname"})},
         }}},
        {{"name", "lava_raw_request"},
         {"description", "Escape hatch: raw REST call under /api/v0.2/. Use only when no other tool covers the need. method: GET|POST|PUT. path: relative path under /api/v0.2/, e.g. 'devicetypes/'."},
         {"inputSchema", {
             {"type", "object"},
             {"properties", {
                 {"method", {{"type", "string"}, {"description", "GET, POST, or PUT"}}},
                 {"path", {{"type", "string"}, {"description", "path relative to /api/v0.2/, e.g. 'devicetypes/'"}}},
                 {"query", {{"type", "string"}, {"description", "optional JSON object of query params, as a JSON string"}}},
                 {"body", {{"type", "string"}, {"description", "optional JSON body, as a JSON string"}}},
             }},
             {"required", json::array({"method", "path"})},
         }}},
    });
}

std::pair<std::string, bool> call_tool(const LavaClient& client, const std::string& name,
                                        const json& args_in) {
    json args = args_in.is_null() ? json::object() : args_in;

    if (name == "lava_list_jobs") {
        std::vector<QueryParam> q = {
            {"state", arg_str(args, "state")},       {"health", arg_str(args, "health")},
            {"device_type", arg_str(args, "device_type")}, {"submitter", arg_str(args, "submitter")},
            {"ordering", arg_str(args, "ordering")}, {"limit", arg_str(args, "limit")},
            {"offset", arg_str(args, "offset")},
        };
        auto r = client.do_request("GET", "/jobs/", q);
        return format_result(r.status, r.body, r.error);
    }

    if (name == "lava_get_job") {
        std::string id = arg_str(args, "job_id");
        if (id.empty()) return {"error: job_id required", true};
        auto r = client.do_request("GET", "/jobs/" + id + "/");
        return format_result(r.status, r.body, r.error);
    }

    if (name == "lava_job_logs") {
        std::string id = arg_str(args, "job_id");
        if (id.empty()) return {"error: job_id required", true};
        std::vector<QueryParam> q = {{"start", arg_str(args, "start")}};
        auto r = client.do_request("GET", "/jobs/" + id + "/logs/", q);
        return format_result(r.status, r.body, r.error);
    }

    if (name == "lava_submit_job") {
        std::string def = arg_str(args, "definition");
        if (def.empty()) return {"error: definition required", true};
        json body = {{"definition", def}};
        auto r = client.do_request("POST", "/jobs/", {}, body);
        return format_result(r.status, r.body, r.error);
    }

    if (name == "lava_cancel_job") {
        std::string id = arg_str(args, "job_id");
        if (id.empty()) return {"error: job_id required", true};
        json body = json::object();
        auto r = client.do_request("POST", "/jobs/" + id + "/cancel/", {}, body);
        return format_result(r.status, r.body, r.error);
    }

    if (name == "lava_list_devices") {
        std::vector<QueryParam> q = {
            {"device_type", arg_str(args, "device_type")},
            {"health", arg_str(args, "health")},
            {"state", arg_str(args, "state")},
        };
        auto r = client.do_request("GET", "/devices/", q);
        return format_result(r.status, r.body, r.error);
    }

    if (name == "lava_get_device") {
        std::string h = arg_str(args, "hostname");
        if (h.empty()) return {"error: hostname required", true};
        auto r = client.do_request("GET", "/devices/" + h + "/");
        return format_result(r.status, r.body, r.error);
    }

    if (name == "lava_raw_request") {
        std::string method = to_upper(arg_str(args, "method"));
        std::string path = arg_str(args, "path");
        if (method != "GET" && method != "POST" && method != "PUT") {
            return {"error: method must be GET, POST, or PUT", true};
        }
        if (path.empty()) return {"error: path required", true};

        std::optional<json> body;
        std::string body_str = arg_str(args, "body");
        if (!body_str.empty()) {
            try {
                body = json::parse(body_str);
            } catch (...) {
                body = std::nullopt;
            }
        }

        std::vector<QueryParam> query;
        std::string query_str = arg_str(args, "query");
        if (!query_str.empty()) {
            try {
                json q = json::parse(query_str);
                if (q.is_object()) {
                    for (auto& [k, v] : q.items()) {
                        if (v.is_string()) query.push_back({k, v.get<std::string>()});
                    }
                }
            } catch (...) {
                // ignore malformed query, proceed without it
            }
        }

        auto r = client.do_request(method, path, query, body);
        return format_result(r.status, r.body, r.error);
    }

    return {"error: unknown tool " + name, true};
}

}  // namespace lava
