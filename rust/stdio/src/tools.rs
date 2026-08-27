// SPDX-License-Identifier: Apache-2.0
// Copyright 2026 lava-toolkit contributors

//! Tool schema definitions and dispatch, independent of transport.

use crate::lava_client::{format_result, LavaClient};
use serde_json::{json, Value};

pub fn tool_list() -> Value {
    json!([
        {
            "name": "lava_list_jobs",
            "description": "List LAVA test jobs. Optional filters: state, health, device_type, submitter, ordering, limit, offset.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "state": {"type": "string", "description": "Submitted|Scheduling|Scheduled|Running|Canceling|Finished"},
                    "health": {"type": "string", "description": "Unknown|Complete|Incomplete|Canceled"},
                    "device_type": {"type": "string", "description": "device type name"},
                    "submitter": {"type": "string", "description": "username"},
                    "ordering": {"type": "string", "description": "e.g. -submit_time"},
                    "limit": {"type": "string", "description": "page size"},
                    "offset": {"type": "string", "description": "page offset"}
                }
            }
        },
        {
            "name": "lava_get_job",
            "description": "Get details of a single LAVA job by id.",
            "inputSchema": {"type": "object", "properties": {"job_id": {"type": "string", "description": "job id"}}, "required": ["job_id"]}
        },
        {
            "name": "lava_job_logs",
            "description": "Fetch log lines for a job, optionally starting at a given line offset.",
            "inputSchema": {"type": "object", "properties": {
                "job_id": {"type": "string", "description": "job id"},
                "start": {"type": "string", "description": "line offset to start from, default 0"}
            }, "required": ["job_id"]}
        },
        {
            "name": "lava_submit_job",
            "description": "Submit a new LAVA job. definition must be a complete LAVA job YAML string.",
            "inputSchema": {"type": "object", "properties": {"definition": {"type": "string", "description": "full job definition YAML"}}, "required": ["definition"]}
        },
        {
            "name": "lava_cancel_job",
            "description": "Cancel a running or queued LAVA job.",
            "inputSchema": {"type": "object", "properties": {"job_id": {"type": "string", "description": "job id"}}, "required": ["job_id"]}
        },
        {
            "name": "lava_list_devices",
            "description": "List LAVA devices. Optional filters: device_type, health, state.",
            "inputSchema": {"type": "object", "properties": {
                "device_type": {"type": "string", "description": "device type name"},
                "health": {"type": "string", "description": "Good|Unknown|Looping|Bad|Maintenance|Retired"},
                "state": {"type": "string", "description": "Idle|Reserved|Running"}
            }}
        },
        {
            "name": "lava_get_device",
            "description": "Get details of a single device by hostname.",
            "inputSchema": {"type": "object", "properties": {"hostname": {"type": "string", "description": "device hostname"}}, "required": ["hostname"]}
        },
        {
            "name": "lava_raw_request",
            "description": "Escape hatch: raw REST call under /api/v0.2/. Use only when no other tool covers the need. method: GET|POST|PUT. path: relative path under /api/v0.2/, e.g. 'devicetypes/'.",
            "inputSchema": {"type": "object", "properties": {
                "method": {"type": "string", "description": "GET, POST, or PUT"},
                "path": {"type": "string", "description": "path relative to /api/v0.2/, e.g. 'devicetypes/'"},
                "query": {"type": "string", "description": "optional JSON object of query params, as a JSON string"},
                "body": {"type": "string", "description": "optional JSON body, as a JSON string"}
            }, "required": ["method", "path"]}
        }
    ])
}

fn arg_str<'a>(args: &'a Value, key: &str) -> &'a str {
    args.get(key).and_then(|v| v.as_str()).unwrap_or("")
}

pub fn call_tool(client: &LavaClient, name: &str, args: &Value) -> (String, bool) {
    let empty = json!({});
    let args = if args.is_null() { &empty } else { args };

    match name {
        "lava_list_jobs" => {
            let query: Vec<(&str, &str)> = vec![
                ("state", arg_str(args, "state")),
                ("health", arg_str(args, "health")),
                ("device_type", arg_str(args, "device_type")),
                ("submitter", arg_str(args, "submitter")),
                ("ordering", arg_str(args, "ordering")),
                ("limit", arg_str(args, "limit")),
                ("offset", arg_str(args, "offset")),
            ];
            let (s, b, e) = client.do_request("GET", "/jobs/", &query, None);
            format_result(s, &b, &e)
        }
        "lava_get_job" => {
            let id = arg_str(args, "job_id");
            if id.is_empty() {
                return ("error: job_id required".to_string(), true);
            }
            let (s, b, e) = client.do_request("GET", &format!("/jobs/{}/", id), &[], None);
            format_result(s, &b, &e)
        }
        "lava_job_logs" => {
            let id = arg_str(args, "job_id");
            if id.is_empty() {
                return ("error: job_id required".to_string(), true);
            }
            let start = arg_str(args, "start");
            let (s, b, e) = client.do_request("GET", &format!("/jobs/{}/logs/", id), &[("start", start)], None);
            format_result(s, &b, &e)
        }
        "lava_submit_job" => {
            let def = arg_str(args, "definition");
            if def.is_empty() {
                return ("error: definition required".to_string(), true);
            }
            let body = json!({"definition": def});
            let (s, b, e) = client.do_request("POST", "/jobs/", &[], Some(&body));
            format_result(s, &b, &e)
        }
        "lava_cancel_job" => {
            let id = arg_str(args, "job_id");
            if id.is_empty() {
                return ("error: job_id required".to_string(), true);
            }
            let body = json!({});
            let (s, b, e) = client.do_request("POST", &format!("/jobs/{}/cancel/", id), &[], Some(&body));
            format_result(s, &b, &e)
        }
        "lava_list_devices" => {
            let query: Vec<(&str, &str)> = vec![
                ("device_type", arg_str(args, "device_type")),
                ("health", arg_str(args, "health")),
                ("state", arg_str(args, "state")),
            ];
            let (s, b, e) = client.do_request("GET", "/devices/", &query, None);
            format_result(s, &b, &e)
        }
        "lava_get_device" => {
            let h = arg_str(args, "hostname");
            if h.is_empty() {
                return ("error: hostname required".to_string(), true);
            }
            let (s, b, e) = client.do_request("GET", &format!("/devices/{}/", h), &[], None);
            format_result(s, &b, &e)
        }
        "lava_raw_request" => {
            let method = arg_str(args, "method").to_uppercase();
            let path = arg_str(args, "path");
            if method != "GET" && method != "POST" && method != "PUT" {
                return ("error: method must be GET, POST, or PUT".to_string(), true);
            }
            if path.is_empty() {
                return ("error: path required".to_string(), true);
            }
            let body_str = arg_str(args, "body");
            let body_val: Option<Value> = if body_str.is_empty() {
                None
            } else {
                serde_json::from_str(body_str).ok()
            };
            let query_str = arg_str(args, "query");
            let query_val: Option<Value> = if query_str.is_empty() {
                None
            } else {
                serde_json::from_str(query_str).ok()
            };
            let query: Vec<(String, String)> = query_val
                .and_then(|v| v.as_object().cloned())
                .map(|m| {
                    m.iter()
                        .filter_map(|(k, v)| v.as_str().map(|s| (k.clone(), s.to_string())))
                        .collect()
                })
                .unwrap_or_default();
            let query_refs: Vec<(&str, &str)> =
                query.iter().map(|(k, v)| (k.as_str(), v.as_str())).collect();
            let (s, b, e) = client.do_request(&method, path, &query_refs, body_val.as_ref());
            format_result(s, &b, &e)
        }
        _ => (format!("error: unknown tool {}", name), true),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn missing_required_arg() {
        let client = LavaClient::new("https://unused.invalid", "tok");
        let (text, is_err) = call_tool(&client, "lava_get_job", &json!({}));
        assert!(is_err);
        assert!(text.contains("job_id required"));
    }

    #[test]
    fn unknown_tool() {
        let client = LavaClient::new("https://unused.invalid", "tok");
        let (text, is_err) = call_tool(&client, "not_a_real_tool", &json!({}));
        assert!(is_err);
        assert!(text.contains("unknown tool"));
    }

    #[test]
    fn raw_request_rejects_bad_method() {
        let client = LavaClient::new("https://unused.invalid", "tok");
        let (_, is_err) = call_tool(
            &client,
            "lava_raw_request",
            &json!({"method": "DELETE", "path": "jobs/1/"}),
        );
        assert!(is_err);
    }

    #[test]
    fn raw_request_requires_path() {
        let client = LavaClient::new("https://unused.invalid", "tok");
        let (_, is_err) = call_tool(&client, "lava_raw_request", &json!({"method": "GET"}));
        assert!(is_err);
    }

    #[test]
    fn tool_list_has_expected_names() {
        let tools = tool_list();
        let names: Vec<&str> = tools
            .as_array()
            .unwrap()
            .iter()
            .map(|t| t["name"].as_str().unwrap())
            .collect();
        assert!(names.contains(&"lava_list_jobs"));
        assert!(names.contains(&"lava_submit_job"));
        assert!(names.contains(&"lava_raw_request"));
        assert_eq!(names.len(), 8);
    }
}
