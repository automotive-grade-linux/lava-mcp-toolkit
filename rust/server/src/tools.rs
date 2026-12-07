// SPDX-License-Identifier: Apache-2.0
// Copyright 2026 lava-toolkit contributors

//! Tool schema definitions and dispatch, independent of transport.
//!
//! Flow, in the order it runs:
//!   1. `TOOLS` declares every tool once. A tool that is a plain REST call
//!      carries a `Route` (method, path template, query map, body keys); the
//!      few tools that need logic (several calls, derived values) have
//!      `route: None` and a function in `call_special`.
//!   2. `tools/list`: `tool_list()` renders the table as MCP JSON.
//!   3. `tools/call`: `call_tool` finds the tool, checks the required
//!      arguments (an error result, never a panic), builds the request from
//!      the route and returns `format_result` of the answer.
//!
//! Every tool carries MCP `annotations`: read-only tools say so, the ones
//! that change the LAVA instance are flagged destructive, so that a client
//! can ask its user before running them.
//!
//! This table mirrors python/*/tools.py (same names, descriptions, routes).

use crate::lava_client::{format_result, Api};
use serde_json::{json, Map, Value};
use std::collections::BTreeMap;
use std::time::{SystemTime, UNIX_EPOCH};

/// Most finished jobs one `lava_jobs_stats` call reads (LAVA returns whole
/// job definitions in a list: 100 jobs are about 0.7 MB).
const STATS_MAX_JOBS: usize = 1000;
const STATS_PAGE: usize = 100;

/// How a plain tool maps to one REST request.
struct Route {
    method: &'static str,
    /// Path under /api/v0.2 with `{arg}` placeholders for required arguments;
    /// an optional `?k=v&...` suffix is a fixed query (e.g. the jobs queue).
    path: &'static str,
    /// (tool argument, LAVA query key) pairs.
    query: &'static [(&'static str, &'static str)],
    /// Tool arguments sent as the JSON body (non-GET only).
    body: &'static [&'static str],
}

/// One declared tool. All arguments are strings (as the schema says).
struct Tool {
    name: &'static str,
    description: &'static str,
    props: &'static [(&'static str, &'static str)],
    required: &'static [&'static str],
    /// True when the tool changes the LAVA instance.
    write: bool,
    route: Option<Route>,
}

const TOOLS: &[Tool] = &[
    Tool {
        name: "lava_list_jobs",
        description: "List LAVA test jobs, newest first when ordering=-submit_time. Filters: state, health, device_type, device, submitter, since_hours (jobs submitted in the last N hours), ordering, limit, offset.",
        props: &[("state", "Submitted|Scheduling|Scheduled|Running|Canceling|Finished"), ("health", "Unknown|Complete|Incomplete|Canceled"), ("device_type", "requested device type name"), ("device", "hostname of the device that ran the job"), ("submitter", "username"), ("since_hours", "only jobs submitted in the last N hours"), ("ordering", "e.g. -submit_time"), ("limit", "page size"), ("offset", "page offset")],
        required: &[],
        write: false,
        route: None,
    },
    Tool {
        name: "lava_get_job",
        description: "Get details of a single LAVA job by id.",
        props: &[("job_id", "job id")],
        required: &["job_id"],
        write: false,
        route: Some(Route { method: "GET", path: "/jobs/{job_id}/", query: &[], body: &[] }),
    },
    Tool {
        name: "lava_job_definition",
        description: "Return the YAML definition that was submitted for a job (as text).",
        props: &[("job_id", "job id")],
        required: &["job_id"],
        write: false,
        route: None,
    },
    Tool {
        name: "lava_job_logs",
        description: "Fetch log lines for a job, optionally starting at a given line offset.",
        props: &[("job_id", "job id"), ("start", "line offset to start from, default 0")],
        required: &["job_id"],
        write: false,
        route: Some(Route { method: "GET", path: "/jobs/{job_id}/logs/", query: &[("start", "start")], body: &[] }),
    },
    Tool {
        name: "lava_job_suites",
        description: "List the test suites of a job.",
        props: &[("job_id", "job id"), ("limit", "page size"), ("offset", "page offset")],
        required: &["job_id"],
        write: false,
        route: Some(Route { method: "GET", path: "/jobs/{job_id}/suites/", query: &[("limit", "limit"), ("offset", "offset")], body: &[] }),
    },
    Tool {
        name: "lava_job_results",
        description: "List the test case results of a job. Optional result filter: pass|fail|skip|unknown.",
        props: &[("job_id", "job id"), ("result", "pass|fail|skip|unknown"), ("limit", "page size"), ("offset", "page offset")],
        required: &["job_id"],
        write: false,
        route: Some(Route { method: "GET", path: "/jobs/{job_id}/tests/", query: &[("result", "result"), ("limit", "limit"), ("offset", "offset")], body: &[] }),
    },
    Tool {
        name: "lava_job_metadata",
        description: "Return the metadata of a job.",
        props: &[("job_id", "job id")],
        required: &["job_id"],
        write: false,
        route: Some(Route { method: "GET", path: "/jobs/{job_id}/metadata/", query: &[], body: &[] }),
    },
    Tool {
        name: "lava_jobs_queue",
        description: "List the jobs waiting for a device (state Submitted), oldest first. Optional: device_type.",
        props: &[("device_type", "requested device type name"), ("limit", "page size"), ("offset", "page offset")],
        required: &[],
        write: false,
        route: Some(Route { method: "GET", path: "/jobs/?state=Submitted&ordering=submit_time", query: &[("device_type", "requested_device_type"), ("limit", "limit"), ("offset", "offset")], body: &[] }),
    },
    Tool {
        name: "lava_validate_job",
        description: "Check a job definition against the schema of the instance, without submitting it. Answers 'Job valid.' or the reason it is invalid.",
        props: &[("definition", "full job definition YAML"), ("strict", "true to reject unknown keys")],
        required: &["definition"],
        write: false,
        route: Some(Route { method: "POST", path: "/jobs/validate/", query: &[], body: &["definition", "strict"] }),
    },
    Tool {
        name: "lava_jobs_stats",
        description: "Count the finished jobs of every device over the last hours (default 24) and rank the devices by failure rate (Incomplete out of Complete + Incomplete). Lists some failed job ids per device. Reads at most 1000 jobs. Optional: device_type.",
        props: &[("hours", "time window in hours, default 24"), ("device_type", "requested device type name")],
        required: &[],
        write: false,
        route: None,
    },
    Tool {
        name: "lava_submit_job",
        description: "Submit a new LAVA job. definition must be a complete LAVA job YAML string.",
        props: &[("definition", "full job definition YAML")],
        required: &["definition"],
        write: true,
        route: Some(Route { method: "POST", path: "/jobs/", query: &[], body: &["definition"] }),
    },
    Tool {
        name: "lava_resubmit_job",
        description: "Submit again the definition of an existing job (creates a new job).",
        props: &[("job_id", "job id")],
        required: &["job_id"],
        write: true,
        route: Some(Route { method: "POST", path: "/jobs/{job_id}/resubmit/", query: &[], body: &[] }),
    },
    Tool {
        name: "lava_cancel_job",
        description: "Cancel a running or queued LAVA job.",
        props: &[("job_id", "job id")],
        required: &["job_id"],
        write: true,
        route: Some(Route { method: "POST", path: "/jobs/{job_id}/cancel/", query: &[], body: &[] }),
    },
    Tool {
        name: "lava_list_device_types",
        description: "List the device types.",
        props: &[("all", "1 to include retired ones"), ("limit", "page size"), ("offset", "page offset")],
        required: &[],
        write: false,
        route: Some(Route { method: "GET", path: "/devicetypes/", query: &[("all", "all"), ("limit", "limit"), ("offset", "offset")], body: &[] }),
    },
    Tool {
        name: "lava_get_device_type",
        description: "Get details of one device type.",
        props: &[("name", "device type name")],
        required: &["name"],
        write: false,
        route: Some(Route { method: "GET", path: "/devicetypes/{name}/", query: &[], body: &[] }),
    },
    Tool {
        name: "lava_device_type_template",
        description: "Return the jinja2 template of a device type.",
        props: &[("name", "device type name")],
        required: &["name"],
        write: false,
        route: Some(Route { method: "GET", path: "/devicetypes/{name}/template/", query: &[], body: &[] }),
    },
    Tool {
        name: "lava_device_type_health_check",
        description: "Return the health-check job definition of a device type.",
        props: &[("name", "device type name")],
        required: &["name"],
        write: false,
        route: Some(Route { method: "GET", path: "/devicetypes/{name}/health_check/", query: &[], body: &[] }),
    },
    Tool {
        name: "lava_set_device_type_template",
        description: "REPLACE the jinja2 template of a device type. It is used by every job on that device type: read the current one first.",
        props: &[("name", "device type name"), ("template", "the complete new template")],
        required: &["name", "template"],
        write: true,
        route: Some(Route { method: "POST", path: "/devicetypes/{name}/template/", query: &[], body: &["template"] }),
    },
    Tool {
        name: "lava_set_device_type_health_check",
        description: "REPLACE the health-check job definition of a device type.",
        props: &[("name", "device type name"), ("config", "the complete new health-check YAML")],
        required: &["name", "config"],
        write: true,
        route: Some(Route { method: "POST", path: "/devicetypes/{name}/health_check/", query: &[], body: &["config"] }),
    },
    Tool {
        name: "lava_list_devices",
        description: "List LAVA devices. Optional filters: device_type, health, state, worker_host; all=1 includes retired devices.",
        props: &[("device_type", "device type name"), ("health", "Good|Unknown|Looping|Bad|Maintenance|Retired"), ("state", "Idle|Reserved|Running"), ("worker_host", "worker hostname"), ("all", "1 to include retired devices"), ("limit", "page size"), ("offset", "page offset")],
        required: &[],
        write: false,
        route: Some(Route { method: "GET", path: "/devices/", query: &[("device_type", "device_type"), ("health", "health"), ("state", "state"), ("worker_host", "worker_host"), ("all", "all"), ("limit", "limit"), ("offset", "offset")], body: &[] }),
    },
    Tool {
        name: "lava_get_device",
        description: "Get details of a single device by hostname.",
        props: &[("hostname", "device hostname")],
        required: &["hostname"],
        write: false,
        route: Some(Route { method: "GET", path: "/devices/{hostname}/", query: &[], body: &[] }),
    },
    Tool {
        name: "lava_device_dictionary",
        description: "Return the device dictionary (jinja2 configuration) of a device. render=1 returns the rendered YAML instead of the raw template.",
        props: &[("hostname", "device hostname"), ("render", "1 for the rendered configuration")],
        required: &["hostname"],
        write: false,
        route: Some(Route { method: "GET", path: "/devices/{hostname}/dictionary/", query: &[("render", "render")], body: &[] }),
    },
    Tool {
        name: "lava_set_device_dictionary",
        description: "REPLACE the device dictionary of a device. Read the current one first.",
        props: &[("hostname", "device hostname"), ("dictionary", "the complete new dictionary")],
        required: &["hostname", "dictionary"],
        write: true,
        route: Some(Route { method: "POST", path: "/devices/{hostname}/dictionary/", query: &[], body: &["dictionary"] }),
    },
    Tool {
        name: "lava_set_device_health",
        description: "Change the health of a device.",
        props: &[("hostname", "device hostname"), ("health", "Good|Unknown|Maintenance|Bad|Retired"), ("reason", "why (optional)")],
        required: &["hostname", "health"],
        write: true,
        route: Some(Route { method: "POST", path: "/devices/{hostname}/set_health/", query: &[], body: &["health", "reason"] }),
    },
    Tool {
        name: "lava_list_workers",
        description: "List the workers.",
        props: &[("all", "1 to include retired workers"), ("limit", "page size"), ("offset", "page offset")],
        required: &[],
        write: false,
        route: Some(Route { method: "GET", path: "/workers/", query: &[("all", "all"), ("limit", "limit"), ("offset", "offset")], body: &[] }),
    },
    Tool {
        name: "lava_get_worker",
        description: "Get details of one worker.",
        props: &[("hostname", "worker hostname")],
        required: &["hostname"],
        write: false,
        route: Some(Route { method: "GET", path: "/workers/{hostname}/", query: &[], body: &[] }),
    },
    Tool {
        name: "lava_worker_config",
        description: "Return the dispatcher configuration file stored for a worker.",
        props: &[("hostname", "worker hostname")],
        required: &["hostname"],
        write: false,
        route: Some(Route { method: "GET", path: "/workers/{hostname}/config/", query: &[], body: &[] }),
    },
    Tool {
        name: "lava_set_worker_health",
        description: "Change the health of a worker.",
        props: &[("hostname", "worker hostname"), ("health", "Active|Maintenance|Retired"), ("reason", "why (optional)")],
        required: &["hostname", "health"],
        write: true,
        route: Some(Route { method: "POST", path: "/workers/{hostname}/set_health/", query: &[], body: &["health", "reason"] }),
    },
    Tool {
        name: "lava_list_tags",
        description: "List the device tags.",
        props: &[("limit", "page size"), ("offset", "page offset")],
        required: &[],
        write: false,
        route: Some(Route { method: "GET", path: "/tags/", query: &[("limit", "limit"), ("offset", "offset")], body: &[] }),
    },
    Tool {
        name: "lava_get_tag",
        description: "Get one device tag by id.",
        props: &[("id", "tag id")],
        required: &["id"],
        write: false,
        route: Some(Route { method: "GET", path: "/tags/{id}/", query: &[], body: &[] }),
    },
    Tool {
        name: "lava_system_info",
        description: "Tell which LAVA instance this server talks to, its version, and the user the tools act as (null for anonymous: only public data is readable then).",
        props: &[],
        required: &[],
        write: false,
        route: None,
    },
    Tool {
        name: "lava_raw_request",
        description: "Escape hatch: raw REST call under /api/v0.2/. Use only when no other tool covers the need. method: GET|POST|PUT. path: relative path under /api/v0.2/, e.g. 'devicetypes/'.",
        props: &[("method", "GET, POST, or PUT"), ("path", "path relative to /api/v0.2/, e.g. 'devicetypes/'"), ("query", "optional JSON object of query params, as a JSON string"), ("body", "optional JSON body, as a JSON string")],
        required: &["method", "path"],
        write: true,
        route: None,
    },

];

/// `tools/list` answer: the table as MCP tool definitions.
pub fn tool_list() -> Value {
    let list: Vec<Value> = TOOLS
        .iter()
        .map(|t| {
            let props: Map<String, Value> = t
                .props
                .iter()
                .map(|(k, d)| (k.to_string(), json!({"type": "string", "description": d})))
                .collect();
            let mut schema = json!({"type": "object", "properties": props});
            if !t.required.is_empty() {
                schema["required"] = json!(t.required);
            }
            let annotations = if t.write {
                json!({"readOnlyHint": false, "destructiveHint": true})
            } else {
                json!({"readOnlyHint": true, "destructiveHint": false, "idempotentHint": true})
            };
            json!({"name": t.name, "description": t.description,
                   "inputSchema": schema, "annotations": annotations})
        })
        .collect();
    Value::Array(list)
}

/// An argument as a string: models send numbers and booleans too.
/// Missing, null and `false` give "".
fn arg(args: &Value, key: &str) -> String {
    match args.get(key) {
        Some(Value::String(s)) => s.clone(),
        Some(Value::Number(n)) => n.to_string(),
        Some(Value::Bool(true)) => "true".to_string(),
        Some(v @ (Value::Object(_) | Value::Array(_))) => v.to_string(),
        _ => String::new(),
    }
}

/// Percent-encode a value for use as one path segment: only unreserved
/// characters stay, so '/' and '..' cannot escape the segment.
fn quote(s: &str) -> String {
    let mut out = String::new();
    for b in s.bytes() {
        if b.is_ascii_alphanumeric() || b"-._~".contains(&b) {
            out.push(b as char);
        } else {
            out.push_str(&format!("%{:02X}", b));
        }
    }
    out
}

/// ISO-8601 UTC time (`2026-12-06T03:30:11Z`) of a Unix timestamp.
/// Civil-from-days algorithm, so no date crate is needed.
fn iso(t: i64) -> String {
    let (days, secs) = (t.div_euclid(86400), t.rem_euclid(86400));
    let z = days + 719468;
    let era = z.div_euclid(146097);
    let doe = z.rem_euclid(146097);
    let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let y = yoe + era * 400 + if m <= 2 { 1 } else { 0 };
    format!("{:04}-{:02}-{:02}T{:02}:{:02}:{:02}Z", y, m, d, secs / 3600, secs % 3600 / 60, secs % 60)
}

/// The time `hours` ago, as LAVA's `*__gt` filters want it.
fn hours_ago(hours: f64) -> String {
    let now = SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_secs() as i64).unwrap_or(0);
    iso(now - (hours * 3600.0) as i64)
}

/// A positive number from `key` (and `alt`), else `default`.
fn hours_arg(args: &Value, key: &str, default: Option<f64>) -> Option<f64> {
    match arg(args, key).parse::<f64>() {
        Ok(h) if h > 0.0 => Some(h),
        _ => default,
    }
}

/// Run one request; query pairs are owned strings, empty values are dropped by the URL builder.
fn send<C: Api>(c: &C, method: &str, path: &str, query: &[(String, String)], body: Option<&Value>) -> (u16, String, Option<String>) {
    let q: Vec<(&str, &str)> = query.iter().map(|(k, v)| (k.as_str(), v.as_str())).collect();
    c.request(method, path, &q, body)
}

fn result<C: Api>(c: &C, method: &str, path: &str, query: &[(String, String)], body: Option<&Value>) -> (String, bool) {
    let (s, b, e) = send(c, method, path, query, body);
    format_result(s, &b, &e)
}

/// lava_list_jobs: friendly argument names renamed to LAVA's filter names.
fn list_jobs<C: Api>(c: &C, args: &Value) -> (String, bool) {
    let mut q: Vec<(String, String)> = ["state", "health", "ordering", "limit", "offset"]
        .iter()
        .map(|k| (k.to_string(), arg(args, k)))
        .collect();
    q.push(("requested_device_type".into(), arg(args, "device_type")));
    q.push(("actual_device".into(), arg(args, "device")));
    q.push(("submitter__username".into(), arg(args, "submitter")));
    if let Some(h) = hours_arg(args, "since_hours", None) {
        q.push(("submit_time__gt".into(), hours_ago(h)));
    }
    result(c, "GET", "/jobs/", &q, None)
}

/// lava_job_definition: LAVA has no endpoint for the definition alone, so
/// read the job and return that field.
fn job_definition<C: Api>(c: &C, args: &Value) -> (String, bool) {
    let (s, b, e) = send(c, "GET", &format!("/jobs/{}/", quote(&arg(args, "job_id"))), &[], None);
    if e.is_some() || s >= 400 {
        return format_result(s, &b, &e);
    }
    match serde_json::from_str::<Value>(&b).ok().and_then(|v| v.get("definition").and_then(|d| d.as_str().map(String::from))) {
        Some(def) => (def, false),
        None => ("error: unexpected answer from LAVA (no definition field)".to_string(), true),
    }
}

/// Counters of one device in lava_jobs_stats.
#[derive(Default)]
struct DeviceStats {
    complete: u64,
    incomplete: u64,
    failed_job_ids: Vec<i64>,
}

/// lava_jobs_stats: failure rate per device. Pages through the finished jobs
/// of the window (LAVA cannot aggregate), keeps counters only.
fn jobs_stats<C: Api>(c: &C, args: &Value, max_jobs: usize) -> (String, bool) {
    let hours = hours_arg(args, "hours", Some(24.0)).unwrap_or(24.0);
    let since = hours_ago(hours);
    let mut devices: BTreeMap<String, DeviceStats> = BTreeMap::new();
    let mut read = 0usize;
    while read < max_jobs {
        let q: Vec<(String, String)> = vec![
            ("state".into(), "Finished".into()),
            ("end_time__gt".into(), since.clone()),
            ("requested_device_type".into(), arg(args, "device_type")),
            ("limit".into(), STATS_PAGE.to_string()),
            ("offset".into(), read.to_string()),
        ];
        let (s, b, e) = send(c, "GET", "/jobs/", &q, None);
        if e.is_some() || s >= 400 {
            return format_result(s, &b, &e);
        }
        let page: Value = serde_json::from_str(&b).unwrap_or(Value::Null);
        let results = page["results"].as_array().cloned().unwrap_or_default();
        for job in &results {
            let name = job["actual_device"].as_str().unwrap_or("(none)").to_string();
            let d = devices.entry(name).or_default();
            match job["health"].as_str() {
                Some("Complete") => d.complete += 1,
                Some("Incomplete") => {
                    d.incomplete += 1;
                    if d.failed_job_ids.len() < 5 {
                        d.failed_job_ids.push(job["id"].as_i64().unwrap_or(0));
                    }
                }
                _ => {}
            }
        }
        read += results.len();
        if results.is_empty() || page["next"].is_null() {
            break;
        }
    }
    let mut rows: Vec<(f64, u64, String, Value)> = devices
        .into_iter()
        .map(|(name, d)| {
            let done = d.complete + d.incomplete;
            let rate = if done > 0 { (d.incomplete as f64 / done as f64 * 1000.0).round() / 1000.0 } else { 0.0 };
            let row = json!({"device": name, "complete": d.complete, "incomplete": d.incomplete,
                             "failed_job_ids": d.failed_job_ids, "failure_rate": rate});
            (rate, d.incomplete, name, row)
        })
        .collect();
    // Worst first; ties: more failures first, then by name.
    rows.sort_by(|a, b| b.0.partial_cmp(&a.0).unwrap().then(b.1.cmp(&a.1)).then(a.2.cmp(&b.2)));
    let devices: Vec<Value> = rows.into_iter().map(|r| r.3).collect();
    let out = json!({"window_hours": hours, "jobs_read": read, "truncated": read >= max_jobs, "devices": devices});
    (out.to_string(), false)
}

/// lava_system_info: instance host, LAVA version and the token's user (never the token).
fn system_info<C: Api>(c: &C) -> (String, bool) {
    let host = c.base_url().split("//").nth(1).unwrap_or("").split(['/', ':']).next().unwrap_or("").to_string();
    let mut out = json!({"instance": host});
    for (key, path) in [("version", "/system/version/"), ("user", "/system/whoami/")] {
        let (s, b, e) = send(c, "GET", path, &[], None);
        if e.is_some() || s >= 400 {
            return format_result(s, &b, &e);
        }
        out[key] = serde_json::from_str::<Value>(&b).ok().and_then(|v| v.get(key).cloned()).unwrap_or(Value::Null);
    }
    (out.to_string(), false)
}

/// lava_raw_request: raw REST call; the method is limited to GET, POST and PUT.
fn raw_request<C: Api>(c: &C, args: &Value) -> (String, bool) {
    let method = arg(args, "method").to_uppercase();
    if method != "GET" && method != "POST" && method != "PUT" {
        return ("error: method must be GET, POST, or PUT".to_string(), true);
    }
    let path = arg(args, "path");
    // Query and body are JSON strings; an unparsable one is ignored.
    let parse = |k: &str| serde_json::from_str::<Value>(&arg(args, k)).ok();
    let query: Vec<(String, String)> = parse("query")
        .and_then(|v| v.as_object().cloned())
        .map(|m| m.iter().filter_map(|(k, v)| v.as_str().map(|s| (k.clone(), s.to_string()))).collect())
        .unwrap_or_default();
    result(c, &method, &path, &query, parse("body").as_ref())
}

/// Run one tool. Returns (text for the model, is_error); never panics on bad input.
pub fn call_tool<C: Api>(client: &C, name: &str, args: &Value) -> (String, bool) {
    let tool = match TOOLS.iter().find(|t| t.name == name) {
        Some(t) => t,
        None => return (format!("error: unknown tool {}", name), true),
    };
    for key in tool.required {
        if arg(args, key).is_empty() {
            return (format!("error: {} required", key), true);
        }
    }
    let route = match &tool.route {
        Some(r) => r,
        None => {
            return match name {
                "lava_list_jobs" => list_jobs(client, args),
                "lava_job_definition" => job_definition(client, args),
                "lava_jobs_stats" => jobs_stats(client, args, STATS_MAX_JOBS),
                "lava_system_info" => system_info(client),
                "lava_raw_request" => raw_request(client, args),
                _ => ("error: tool has no route".to_string(), true),
            }
        }
    };

    let (mut path, fixed) = match route.path.split_once('?') {
        Some((p, f)) => (p.to_string(), f),
        None => (route.path.to_string(), ""),
    };
    for key in tool.required {
        path = path.replace(&format!("{{{}}}", key), &quote(&arg(args, key)));
    }
    let mut query: Vec<(String, String)> = fixed
        .split('&')
        .filter_map(|kv| kv.split_once('='))
        .map(|(k, v)| (k.to_string(), v.to_string()))
        .collect();
    query.extend(route.query.iter().map(|(a, k)| (k.to_string(), arg(args, a))));
    let body = if route.method == "GET" {
        None
    } else {
        let mut m = Map::new();
        for k in route.body {
            let v = arg(args, k);
            if v.is_empty() {
                continue;
            }
            // `strict` arrives as a string but LAVA wants a JSON boolean.
            m.insert(k.to_string(), if *k == "strict" { json!(v.to_lowercase() == "true") } else { json!(v) });
        }
        Some(Value::Object(m))
    };
    result(client, route.method, &path, &query, body.as_ref())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::RefCell;

    /// One recorded request: method, path, non-empty query pairs, body.
    type Call = (String, String, Vec<(String, String)>, Option<Value>);

    /// Stands in for LavaClient: records requests, plays back queued
    /// answers (status, body), then a harmless `200 {}`.
    struct Fake {
        answers: RefCell<Vec<(u16, String)>>,
        calls: RefCell<Vec<Call>>,
    }

    impl Fake {
        fn new(answers: Vec<(u16, &str)>) -> Self {
            Fake {
                answers: RefCell::new(answers.into_iter().rev().map(|(s, b)| (s, b.to_string())).collect()),
                calls: RefCell::new(vec![]),
            }
        }
    }

    impl Api for Fake {
        fn base_url(&self) -> &str {
            "https://lava.example.org"
        }
        fn request(&self, method: &str, path: &str, query: &[(&str, &str)], body: Option<&Value>) -> (u16, String, Option<String>) {
            let q = query.iter().filter(|(_, v)| !v.is_empty()).map(|(k, v)| (k.to_string(), v.to_string())).collect();
            self.calls.borrow_mut().push((method.to_string(), path.to_string(), q, body.cloned()));
            let (s, b) = self.answers.borrow_mut().pop().unwrap_or((200, "{}".to_string()));
            (s, b, None)
        }
    }

    fn q(pairs: &[(&str, &str)]) -> Vec<(String, String)> {
        pairs.iter().map(|(k, v)| (k.to_string(), v.to_string())).collect()
    }

    /// Call `tool` and check the single request it made.
    fn check(tool: &str, args: Value, method: &str, path: &str, query: &[(&str, &str)], body: Option<Value>) {
        let f = Fake::new(vec![]);
        let (_, is_err) = call_tool(&f, tool, &args);
        assert!(!is_err, "{}", tool);
        let calls = f.calls.borrow();
        assert_eq!(calls.len(), 1, "{}", tool);
        assert_eq!(calls[0], (method.to_string(), path.to_string(), q(query), body), "{}", tool);
    }

    const WRITE_TOOLS: &[&str] = &[
        "lava_submit_job", "lava_resubmit_job", "lava_cancel_job", "lava_set_device_type_template",
        "lava_set_device_type_health_check", "lava_set_device_dictionary", "lava_set_device_health",
        "lava_set_worker_health", "lava_raw_request",
    ];

    /// Names are unique, and exactly WRITE_TOOLS are flagged as changing LAVA.
    #[test]
    fn table_names_and_annotations() {
        let list = tool_list();
        let tools = list.as_array().unwrap();
        let mut names: Vec<&str> = tools.iter().map(|t| t["name"].as_str().unwrap()).collect();
        let total = names.len();
        names.sort();
        names.dedup();
        assert_eq!(names.len(), total, "duplicate tool name");
        let mut flagged: Vec<&str> = tools
            .iter()
            .filter(|t| t["annotations"]["readOnlyHint"] == false)
            .map(|t| t["name"].as_str().unwrap())
            .collect();
        flagged.sort();
        let mut expected = WRITE_TOOLS.to_vec();
        expected.sort();
        assert_eq!(flagged, expected);
    }

    /// Every `required` entry is a declared property, and an empty call
    /// is refused before any request is sent.
    #[test]
    fn required_arguments_are_declared_and_enforced() {
        for t in TOOLS {
            for r in t.required {
                assert!(t.props.iter().any(|(k, _)| k == r), "{} {}", t.name, r);
            }
            if !t.required.is_empty() {
                let f = Fake::new(vec![]);
                let (text, is_err) = call_tool(&f, t.name, &json!({}));
                assert!(is_err && text.contains("required"), "{}", t.name);
                assert!(f.calls.borrow().is_empty(), "{}", t.name);
            }
        }
    }

    /// Each plain read tool becomes one exact REST request.
    #[test]
    fn reads_map_to_routes() {
        check("lava_job_suites", json!({"job_id": "7", "limit": "5"}), "GET", "/jobs/7/suites/", &[("limit", "5")], None);
        check("lava_job_results", json!({"job_id": 7, "result": "fail"}), "GET", "/jobs/7/tests/", &[("result", "fail")], None);
        check("lava_job_metadata", json!({"job_id": "7"}), "GET", "/jobs/7/metadata/", &[], None);
        check("lava_get_device_type", json!({"name": "qemu"}), "GET", "/devicetypes/qemu/", &[], None);
        check("lava_device_type_template", json!({"name": "qemu"}), "GET", "/devicetypes/qemu/template/", &[], None);
        check("lava_device_type_health_check", json!({"name": "qemu"}), "GET", "/devicetypes/qemu/health_check/", &[], None);
        check("lava_device_dictionary", json!({"hostname": "d1", "render": "1"}), "GET", "/devices/d1/dictionary/", &[("render", "1")], None);
        check("lava_list_devices", json!({"worker_host": "w1", "all": "1"}), "GET", "/devices/", &[("worker_host", "w1"), ("all", "1")], None);
        check("lava_list_workers", json!({}), "GET", "/workers/", &[], None);
        check("lava_worker_config", json!({"hostname": "w1"}), "GET", "/workers/w1/config/", &[], None);
        check("lava_get_tag", json!({"id": "3"}), "GET", "/tags/3/", &[], None);
    }

    /// The queue is the Submitted jobs in submit order, narrowed by device type.
    #[test]
    fn jobs_queue_asks_for_submitted_jobs_oldest_first() {
        check("lava_jobs_queue", json!({"device_type": "qemu"}), "GET", "/jobs/",
              &[("state", "Submitted"), ("ordering", "submit_time"), ("requested_device_type", "qemu")], None);
    }

    /// Write tools: POST with the body field names LAVA's REST views read.
    #[test]
    fn writes_map_to_routes() {
        check("lava_resubmit_job", json!({"job_id": "7"}), "POST", "/jobs/7/resubmit/", &[], Some(json!({})));
        check("lava_set_device_type_template", json!({"name": "qemu", "template": "T"}), "POST", "/devicetypes/qemu/template/", &[], Some(json!({"template": "T"})));
        check("lava_set_device_type_health_check", json!({"name": "qemu", "config": "C"}), "POST", "/devicetypes/qemu/health_check/", &[], Some(json!({"config": "C"})));
        check("lava_set_device_dictionary", json!({"hostname": "d1", "dictionary": "D"}), "POST", "/devices/d1/dictionary/", &[], Some(json!({"dictionary": "D"})));
        check("lava_set_device_health", json!({"hostname": "d1", "health": "Bad", "reason": "r"}), "POST", "/devices/d1/set_health/", &[], Some(json!({"health": "Bad", "reason": "r"})));
        check("lava_set_worker_health", json!({"hostname": "w1", "health": "Active"}), "POST", "/workers/w1/set_health/", &[], Some(json!({"health": "Active"})));
    }

    /// `strict` arrives as a string from the model but LAVA wants a JSON boolean.
    #[test]
    fn validate_sends_strict_as_boolean() {
        check("lava_validate_job", json!({"definition": "x: 1", "strict": "true"}), "POST", "/jobs/validate/", &[],
              Some(json!({"definition": "x: 1", "strict": true})));
    }

    /// A job id with '/' is percent-encoded, so it cannot reach another endpoint.
    #[test]
    fn path_values_cannot_escape_their_segment() {
        let f = Fake::new(vec![]);
        call_tool(&f, "lava_cancel_job", &json!({"job_id": "1/../../devices"}));
        assert_eq!(f.calls.borrow()[0].1, "/jobs/1%2F..%2F..%2Fdevices/cancel/");
    }

    /// device_type, device and submitter are renamed to LAVA's filter names;
    /// since_hours adds an ISO-8601 submit_time__gt, and only then.
    #[test]
    fn list_jobs_renames_filters() {
        let f = Fake::new(vec![]);
        call_tool(&f, "lava_list_jobs", &json!({"device_type": "qemu", "device": "q1", "submitter": "bob", "state": "Finished", "since_hours": 2}));
        call_tool(&f, "lava_list_jobs", &json!({}));
        let calls = f.calls.borrow();
        let first = &calls[0].2;
        for pair in [("requested_device_type", "qemu"), ("actual_device", "q1"), ("submitter__username", "bob"), ("state", "Finished")] {
            assert!(first.contains(&(pair.0.to_string(), pair.1.to_string())), "{:?}", pair);
        }
        assert!(first.iter().all(|(k, _)| k != "device_type" && k != "submitter"));
        let since = &first.iter().find(|(k, _)| k == "submit_time__gt").unwrap().1;
        assert_eq!(since.len(), 20);
        assert!(since.ends_with('Z') && since.as_bytes()[10] == b'T');
        assert!(calls[1].2.iter().all(|(k, _)| k != "submit_time__gt"));
    }

    /// Known timestamps convert correctly (no date crate is used).
    #[test]
    fn iso_formats_unix_time() {
        assert_eq!(iso(0), "1970-01-01T00:00:00Z");
        assert_eq!(iso(1_700_000_000), "2023-11-14T22:13:20Z");
        assert_eq!(iso(1_709_164_800), "2024-02-29T00:00:00Z");
    }

    /// lava_job_definition returns the bare YAML; errors are passed on.
    #[test]
    fn job_definition_extracts_the_field() {
        let f = Fake::new(vec![(200, r#"{"id":7,"definition":"device_type: qemu\n"}"#)]);
        assert_eq!(call_tool(&f, "lava_job_definition", &json!({"job_id": "7"})), ("device_type: qemu\n".to_string(), false));
        let f = Fake::new(vec![(404, r#"{"detail":"Not found."}"#)]);
        let (text, is_err) = call_tool(&f, "lava_job_definition", &json!({"job_id": "7"}));
        assert!(is_err && text.contains("HTTP 404"));
        let f = Fake::new(vec![(200, "[]")]);
        assert!(call_tool(&f, "lava_job_definition", &json!({"job_id": "7"})).1);
    }

    fn page(jobs: &[(i64, &str, &str)], more: bool) -> (u16, String) {
        let results: Vec<Value> = jobs.iter().map(|(i, d, h)| json!({"id": i, "actual_device": d, "health": h})).collect();
        (200, json!({"results": results, "next": if more { json!("x") } else { Value::Null }}).to_string())
    }

    fn fake_pages(pages: Vec<(u16, String)>) -> Fake {
        let f = Fake::new(vec![]);
        *f.answers.borrow_mut() = pages.into_iter().rev().collect();
        f
    }

    /// Two pages are merged; Canceled jobs do not count; worst device first.
    #[test]
    fn stats_rank_devices_over_pages() {
        let f = fake_pages(vec![
            page(&[(1, "a", "Complete"), (2, "b", "Incomplete"), (3, "b", "Complete")], true),
            page(&[(4, "a", "Complete"), (5, "b", "Incomplete"), (6, "a", "Canceled"), (7, "c", "Incomplete")], false),
        ]);
        let (text, is_err) = call_tool(&f, "lava_jobs_stats", &json!({"hours": "6", "device_type": "qemu"}));
        assert!(!is_err);
        let out: Value = serde_json::from_str(&text).unwrap();
        let names: Vec<&str> = out["devices"].as_array().unwrap().iter().map(|d| d["device"].as_str().unwrap()).collect();
        assert_eq!(names, ["c", "b", "a"]);
        let b = &out["devices"][1];
        assert_eq!((b["complete"].as_u64(), b["incomplete"].as_u64(), b["failure_rate"].as_f64()), (Some(1), Some(2), Some(0.667)));
        assert_eq!(b["failed_job_ids"], json!([2, 5]));
        assert_eq!((out["jobs_read"].as_u64(), out["truncated"].as_bool(), out["window_hours"].as_f64()), (Some(7), Some(false), Some(6.0)));
        let calls = f.calls.borrow();
        assert_eq!(calls[0].2.iter().find(|(k, _)| k == "offset").unwrap().1, "0");
        assert_eq!(calls[1].2.iter().find(|(k, _)| k == "offset").unwrap().1, "3");
        assert!(calls[0].2.contains(&("requested_device_type".to_string(), "qemu".to_string())));
    }

    /// With a cap of 2 jobs the answer says it is truncated and no third page is asked.
    #[test]
    fn stats_stop_at_the_cap() {
        let f = fake_pages(vec![page(&[(1, "a", "Complete"), (2, "a", "Complete")], true)]);
        let (text, _) = jobs_stats(&f, &json!({}), 2);
        let out: Value = serde_json::from_str(&text).unwrap();
        assert_eq!(out["truncated"], true);
        assert_eq!(f.calls.borrow().len(), 1);
    }

    /// A failing page ends the call with that error, not a half result.
    #[test]
    fn stats_page_error_is_passed_on() {
        let f = Fake::new(vec![(403, "no")]);
        let (text, is_err) = call_tool(&f, "lava_jobs_stats", &json!({}));
        assert!(is_err && text.contains("HTTP 403"));
    }

    /// Host from the base URL; version and user from the two system endpoints.
    #[test]
    fn system_info_combines_three_facts() {
        let f = Fake::new(vec![(200, r#"{"version":"2026.01"}"#), (200, r#"{"user":"bob"}"#)]);
        let (text, is_err) = call_tool(&f, "lava_system_info", &json!({}));
        assert!(!is_err);
        assert_eq!(serde_json::from_str::<Value>(&text).unwrap(), json!({"instance": "lava.example.org", "version": "2026.01", "user": "bob"}));
        let paths: Vec<String> = f.calls.borrow().iter().map(|c| c.1.clone()).collect();
        assert_eq!(paths, ["/system/version/", "/system/whoami/"]);
    }

    #[test]
    fn unknown_tool() {
        let (text, is_err) = call_tool(&Fake::new(vec![]), "not_a_real_tool", &json!({}));
        assert!(is_err && text.contains("unknown tool"));
    }

    #[test]
    fn raw_request_rejects_bad_method_and_requires_path() {
        let f = Fake::new(vec![]);
        assert!(call_tool(&f, "lava_raw_request", &json!({"method": "DELETE", "path": "jobs/1/"})).1);
        assert!(call_tool(&f, "lava_raw_request", &json!({"method": "GET"})).1);
        assert!(f.calls.borrow().is_empty());
    }

    #[test]
    fn raw_request_passes_query_and_body() {
        check("lava_raw_request", json!({"method": "post", "path": "x/", "query": "{\"a\":\"1\"}", "body": "{\"b\":2}"}),
              "POST", "x/", &[("a", "1")], Some(json!({"b": 2})));
    }
}
