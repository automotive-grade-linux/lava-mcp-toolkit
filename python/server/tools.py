# SPDX-License-Identifier: Apache-2.0
# Copyright 2026 lava-toolkit contributors

"""Tool schema definitions and dispatch, independent of transport.

Flow, in the order it runs:
  1. Import time: every tool is declared once with `_add`. A tool that is a
     plain REST call carries a route (method, path template, query map, body
     keys); the few tools that need logic (several calls, derived values) are
     functions in `_SPECIAL` instead.
  2. `tools/list`: the transport returns TOOLS as is.
  3. `tools/call`: `call_tool` finds the tool, checks the required arguments
     (an error result, never an exception), builds the request from the route
     and returns `format_result(...)` of the answer.

Every tool carries MCP `annotations`: read-only tools say so, the ones that
change the LAVA instance are flagged destructive, so that a client can ask
its user before running them.
"""
from __future__ import annotations

import datetime
import json
import urllib.parse

from lava_client import LavaClient, format_result

# Most finished jobs one lava_jobs_stats call reads (LAVA returns whole job
# definitions in a list: 100 jobs are about 0.7 MB).
STATS_MAX_JOBS = 1000
STATS_PAGE = 100

# Compact JSON with sorted keys: the same bytes the Rust server prints
# (serde_json keeps its maps sorted).
_COMPACT = {"separators": (",", ":"), "sort_keys": True}

# MCP annotations (see the module docstring).
READ = {"readOnlyHint": True, "destructiveHint": False, "idempotentHint": True}
WRITE = {"readOnlyHint": False, "destructiveHint": True}


def _schema(props: dict, required: list[str] | None = None) -> dict:
    s = {"type": "object", "properties": props}
    if required:
        s["required"] = required
    return s


def _str(desc: str) -> dict:
    return {"type": "string", "description": desc}


TOOLS: list[dict] = []
# tool name -> (method, path template, {argument: query key}, [body keys])
_ROUTES: dict[str, tuple] = {}
# tool name -> required argument names
_REQUIRED: dict[str, list[str]] = {}
# tool name -> function(client, args) for the tools that need logic
_SPECIAL: dict = {}


def _add(name, description, props=None, required=(), route=None, write=False):
    """Declare one tool. `props` maps argument name -> description (all
    arguments are strings); `route` is described at `_ROUTES`."""
    props = props or {}
    TOOLS.append({
        "name": name,
        "description": description,
        "inputSchema": _schema({k: _str(v) for k, v in props.items()}, list(required)),
        "annotations": WRITE if write else READ,
    })
    _REQUIRED[name] = list(required)
    if route:
        _ROUTES[name] = route


def _same(*keys: str) -> dict:
    """Query map for arguments that are passed to LAVA under the same name."""
    return {k: k for k in keys}


PAGE = {"limit": "page size", "offset": "page offset"}

# ---------------------------------------------------------------- jobs ----
_JOB_ID = {"job_id": "job id"}
_add("lava_list_jobs",
     "List LAVA test jobs, newest first when ordering=-submit_time. Filters: state, health, "
     "device_type, device, submitter, since_hours (jobs submitted in the last N hours), "
     "ordering, limit, offset.",
     {"state": "Submitted|Scheduling|Scheduled|Running|Canceling|Finished",
      "health": "Unknown|Complete|Incomplete|Canceled",
      "device_type": "requested device type name",
      "device": "hostname of the device that ran the job",
      "submitter": "username",
      "since_hours": "only jobs submitted in the last N hours",
      "ordering": "e.g. -submit_time", **PAGE})
_add("lava_get_job", "Get details of a single LAVA job by id.", _JOB_ID, ["job_id"],
     ("GET", "/jobs/{job_id}/", {}, []))
_add("lava_job_definition",
     "Return the YAML definition that was submitted for a job (as text).", _JOB_ID, ["job_id"])
_add("lava_job_logs", "Fetch log lines for a job, optionally starting at a given line offset.",
     {**_JOB_ID, "start": "line offset to start from, default 0"}, ["job_id"],
     ("GET", "/jobs/{job_id}/logs/", _same("start"), []))
_add("lava_job_suites", "List the test suites of a job.", {**_JOB_ID, **PAGE}, ["job_id"],
     ("GET", "/jobs/{job_id}/suites/", _same("limit", "offset"), []))
_add("lava_job_results",
     "List the test case results of a job. Optional result filter: pass|fail|skip|unknown.",
     {**_JOB_ID, "result": "pass|fail|skip|unknown", **PAGE}, ["job_id"],
     ("GET", "/jobs/{job_id}/tests/", _same("result", "limit", "offset"), []))
_add("lava_job_metadata", "Return the metadata of a job.", _JOB_ID, ["job_id"],
     ("GET", "/jobs/{job_id}/metadata/", {}, []))
_add("lava_jobs_queue",
     "List the jobs waiting for a device (state Submitted), oldest first. Optional: device_type.",
     {"device_type": "requested device type name", **PAGE},
     route=("GET", "/jobs/?state=Submitted&ordering=submit_time",
            {"device_type": "requested_device_type", "limit": "limit", "offset": "offset"}, []))
_add("lava_validate_job",
     "Check a job definition against the schema of the instance, without submitting it. "
     "Answers 'Job valid.' or the reason it is invalid.",
     {"definition": "full job definition YAML", "strict": "true to reject unknown keys"},
     ["definition"], ("POST", "/jobs/validate/", {}, ["definition", "strict"]))
_add("lava_jobs_stats",
     "Count the finished jobs of every device over the last hours (default 24) and rank the "
     "devices by failure rate (Incomplete out of Complete + Incomplete). Lists some failed job "
     "ids per device. Reads at most %d jobs. Optional: device_type." % STATS_MAX_JOBS,
     {"hours": "time window in hours, default 24", "device_type": "requested device type name"})
_add("lava_submit_job",
     "Submit a new LAVA job. definition must be a complete LAVA job YAML string.",
     {"definition": "full job definition YAML"}, ["definition"],
     ("POST", "/jobs/", {}, ["definition"]), write=True)
_add("lava_resubmit_job", "Submit again the definition of an existing job (creates a new job).",
     _JOB_ID, ["job_id"], ("POST", "/jobs/{job_id}/resubmit/", {}, []), write=True)
_add("lava_cancel_job", "Cancel a running or queued LAVA job.", _JOB_ID, ["job_id"],
     ("POST", "/jobs/{job_id}/cancel/", {}, []), write=True)

# ------------------------------------------------------- device types ----
_DT = {"name": "device type name"}
_add("lava_list_device_types", "List the device types.", {"all": "1 to include retired ones", **PAGE},
     route=("GET", "/devicetypes/", _same("all", "limit", "offset"), []))
_add("lava_get_device_type", "Get details of one device type.", _DT, ["name"],
     ("GET", "/devicetypes/{name}/", {}, []))
_add("lava_device_type_template", "Return the jinja2 template of a device type.", _DT, ["name"],
     ("GET", "/devicetypes/{name}/template/", {}, []))
_add("lava_device_type_health_check",
     "Return the health-check job definition of a device type.", _DT, ["name"],
     ("GET", "/devicetypes/{name}/health_check/", {}, []))
_add("lava_set_device_type_template",
     "REPLACE the jinja2 template of a device type. It is used by every job on that device type: "
     "read the current one first.",
     {**_DT, "template": "the complete new template"}, ["name", "template"],
     ("POST", "/devicetypes/{name}/template/", {}, ["template"]), write=True)
_add("lava_set_device_type_health_check",
     "REPLACE the health-check job definition of a device type.",
     {**_DT, "config": "the complete new health-check YAML"}, ["name", "config"],
     ("POST", "/devicetypes/{name}/health_check/", {}, ["config"]), write=True)

# ------------------------------------------------------------ devices ----
_DEV = {"hostname": "device hostname"}
_add("lava_list_devices",
     "List LAVA devices. Optional filters: device_type, health, state, worker_host; all=1 "
     "includes retired devices.",
     {"device_type": "device type name",
      "health": "Good|Unknown|Looping|Bad|Maintenance|Retired",
      "state": "Idle|Reserved|Running",
      "worker_host": "worker hostname",
      "all": "1 to include retired devices", **PAGE},
     route=("GET", "/devices/", _same("device_type", "health", "state", "worker_host", "all",
                                      "limit", "offset"), []))
_add("lava_get_device", "Get details of a single device by hostname.", _DEV, ["hostname"],
     ("GET", "/devices/{hostname}/", {}, []))
_add("lava_device_dictionary",
     "Return the device dictionary (jinja2 configuration) of a device. render=1 returns the "
     "rendered YAML instead of the raw template.",
     {**_DEV, "render": "1 for the rendered configuration"}, ["hostname"],
     ("GET", "/devices/{hostname}/dictionary/", _same("render"), []))
_add("lava_set_device_dictionary",
     "REPLACE the device dictionary of a device. Read the current one first.",
     {**_DEV, "dictionary": "the complete new dictionary"}, ["hostname", "dictionary"],
     ("POST", "/devices/{hostname}/dictionary/", {}, ["dictionary"]), write=True)
_add("lava_set_device_health",
     "Change the health of a device.",
     {**_DEV, "health": "Good|Unknown|Maintenance|Bad|Retired", "reason": "why (optional)"},
     ["hostname", "health"],
     ("POST", "/devices/{hostname}/set_health/", {}, ["health", "reason"]), write=True)

# ------------------------------------------------------------ workers ----
_WK = {"hostname": "worker hostname"}
_add("lava_list_workers", "List the workers.", {"all": "1 to include retired workers", **PAGE},
     route=("GET", "/workers/", _same("all", "limit", "offset"), []))
_add("lava_get_worker", "Get details of one worker.", _WK, ["hostname"],
     ("GET", "/workers/{hostname}/", {}, []))
_add("lava_worker_config", "Return the dispatcher configuration file stored for a worker.", _WK,
     ["hostname"], ("GET", "/workers/{hostname}/config/", {}, []))
_add("lava_set_worker_health", "Change the health of a worker.",
     {**_WK, "health": "Active|Maintenance|Retired", "reason": "why (optional)"},
     ["hostname", "health"],
     ("POST", "/workers/{hostname}/set_health/", {}, ["health", "reason"]), write=True)

# --------------------------------------------------------------- misc ----
_add("lava_list_tags", "List the device tags.", PAGE,
     route=("GET", "/tags/", _same("limit", "offset"), []))
_add("lava_get_tag", "Get one device tag by id.", {"id": "tag id"}, ["id"],
     ("GET", "/tags/{id}/", {}, []))
_add("lava_system_info",
     "Tell which LAVA instance this server talks to, its version, and the user the tools act as "
     "(null for anonymous: only public data is readable then).")
_add("lava_raw_request",
     "Escape hatch: raw REST call under /api/v0.2/. Use only when no other tool covers "
     "the need. method: GET|POST|PUT. path: relative path under /api/v0.2/, e.g. 'devicetypes/'.",
     {"method": "GET, POST, or PUT",
      "path": "path relative to /api/v0.2/, e.g. 'devicetypes/'",
      "query": "optional JSON object of query params, as a JSON string",
      "body": "optional JSON body, as a JSON string"},
     ["method", "path"], write=True)


def _arg(args: dict, key: str) -> str:
    """Argument as a string: models send numbers and booleans too."""
    v = args.get(key)
    if v is None or v is False:
        return ""
    return json.dumps(v) if isinstance(v, (bool, dict, list)) else str(v)


def _hours_ago(hours: float) -> str:
    """ISO-8601 UTC timestamp `hours` before now, as LAVA's *__gt filters want it."""
    t = datetime.datetime.now(datetime.timezone.utc) - datetime.timedelta(hours=hours)
    return t.strftime("%Y-%m-%dT%H:%M:%SZ")


def _hours(args: dict, default: float | None) -> float | None:
    """The `hours` / `since_hours` argument as a positive number, else `default`."""
    try:
        h = float(_arg(args, "hours") or _arg(args, "since_hours"))
    except ValueError:
        return default
    return h if h > 0 else default


def _list_jobs(client: LavaClient, args: dict) -> tuple[str, bool]:
    """Jobs list. The tool arguments are friendlier than LAVA's filter names
    (device_type, device, submitter are not filters of /jobs/ as such)."""
    q = {k: _arg(args, k) for k in ("state", "health", "ordering", "limit", "offset")}
    q["requested_device_type"] = _arg(args, "device_type")
    q["actual_device"] = _arg(args, "device")
    q["submitter__username"] = _arg(args, "submitter")
    hours = _hours({"since_hours": _arg(args, "since_hours")}, None)
    if hours:
        q["submit_time__gt"] = _hours_ago(hours)
    return format_result(*client.do("GET", "/jobs/", q))


def _job_definition(client: LavaClient, args: dict) -> tuple[str, bool]:
    """LAVA has no endpoint for the definition alone: read the job, return that field."""
    status, text, err = client.do("GET", f"/jobs/{_quote(_arg(args, 'job_id'))}/")
    if err or status >= 400:
        return format_result(status, text, err)
    try:
        return json.loads(text)["definition"], False
    except (ValueError, KeyError, TypeError):
        return "error: unexpected answer from LAVA (no definition field)", True


def _jobs_stats(client: LavaClient, args: dict) -> tuple[str, bool]:
    """Failure rate per device. Pages through the finished jobs of the window
    (LAVA cannot aggregate), keeps counters only, never the job bodies."""
    hours = _hours(args, 24.0)
    query = {"state": "Finished", "end_time__gt": _hours_ago(hours),
             "requested_device_type": _arg(args, "device_type"), "limit": STATS_PAGE}
    devices: dict[str, dict] = {}
    read = 0
    while read < STATS_MAX_JOBS:
        query["offset"] = read
        status, text, err = client.do("GET", "/jobs/", query)
        if err or status >= 400:
            return format_result(status, text, err)
        page = json.loads(text)
        for job in page["results"]:
            d = devices.setdefault(job.get("actual_device") or "(none)", {
                "device": job.get("actual_device") or "(none)", "complete": 0, "incomplete": 0,
                "failed_job_ids": []})
            if job["health"] == "Complete":
                d["complete"] += 1
            elif job["health"] == "Incomplete":
                d["incomplete"] += 1
                if len(d["failed_job_ids"]) < 5:
                    d["failed_job_ids"].append(job["id"])
        read += len(page["results"])
        if not page["results"] or not page.get("next"):
            break
    rows = []
    for d in devices.values():
        done = d["complete"] + d["incomplete"]
        d["failure_rate"] = round(d["incomplete"] / done, 3) if done else 0.0
        rows.append(d)
    rows.sort(key=lambda d: (-d["failure_rate"], -d["incomplete"], d["device"]))
    return json.dumps({"window_hours": hours, "jobs_read": read,
                       "truncated": read >= STATS_MAX_JOBS, "devices": rows}, **_COMPACT), False


def _system_info(client: LavaClient, args: dict) -> tuple[str, bool]:
    """Instance host, LAVA version and the user the token belongs to (never the token)."""
    out = {"instance": urllib.parse.urlsplit(client.base_url).hostname}
    for key, path in (("version", "/system/version/"), ("user", "/system/whoami/")):
        status, text, err = client.do("GET", path)
        if err or status >= 400:
            return format_result(status, text, err)
        out[key] = json.loads(text).get(key)
    return json.dumps(out, **_COMPACT), False


def _raw_request(client: LavaClient, args: dict) -> tuple[str, bool]:
    """Raw REST call; the method is limited to GET, POST and PUT."""
    method = _arg(args, "method").upper()
    if method not in ("GET", "POST", "PUT"):
        return "error: method must be GET, POST, or PUT", True
    if not _arg(args, "path"):
        return "error: path required", True
    parsed = {}
    for key in ("query", "body"):
        try:
            parsed[key] = json.loads(args[key]) if args.get(key) else None
        except (json.JSONDecodeError, TypeError):
            parsed[key] = None
    return format_result(*client.do(method, _arg(args, "path"), parsed["query"], parsed["body"]))


_SPECIAL.update({
    "lava_list_jobs": _list_jobs,
    "lava_job_definition": _job_definition,
    "lava_jobs_stats": _jobs_stats,
    "lava_system_info": _system_info,
    "lava_raw_request": _raw_request,
})


def _quote(value: str) -> str:
    """Percent-encode a value for use as one path segment ('/' and '..' cannot escape it)."""
    return urllib.parse.quote(value, safe="")


def call_tool(client: LavaClient, name: str, args: dict | None) -> tuple[str, bool]:
    """Run one tool. Returns (text for the model, is_error); never raises on bad input."""
    args = args if isinstance(args, dict) else {}
    if name not in _REQUIRED:
        return f"error: unknown tool {name}", True
    for key in _REQUIRED[name]:
        if not _arg(args, key):
            return f"error: {key} required", True
    if name in _SPECIAL:
        return _SPECIAL[name](client, args)

    method, path, query_map, body_keys = _ROUTES[name]
    path_query = {}
    if "?" in path:  # fixed query part of the route (e.g. the jobs queue)
        path, fixed = path.split("?", 1)
        path_query = dict(urllib.parse.parse_qsl(fixed))
    path = path.format_map({k: _quote(_arg(args, k)) for k in _REQUIRED[name]})
    query = {**path_query, **{api: _arg(args, arg) for arg, api in query_map.items()}}
    body = None
    if method != "GET":
        body = {k: args[k] for k in body_keys if _arg(args, k)}
        if "strict" in body:
            body["strict"] = _arg(args, "strict").lower() == "true"
    return format_result(*client.do(method, path, query, body))
