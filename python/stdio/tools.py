# SPDX-License-Identifier: Apache-2.0
# Copyright 2026 lava-toolkit contributors

"""Tool schema definitions and dispatch, independent of transport."""
from __future__ import annotations

import json

from lava_client import LavaClient, format_result


def _schema(props: dict, required: list[str] | None = None) -> dict:
    s = {"type": "object", "properties": props}
    if required:
        s["required"] = required
    return s


def _str(desc: str) -> dict:
    return {"type": "string", "description": desc}


TOOLS = [
    {
        "name": "lava_list_jobs",
        "description": "List LAVA test jobs. Optional filters: state, health, device_type, submitter, ordering, limit, offset.",
        "inputSchema": _schema({
            "state": _str("Submitted|Scheduling|Scheduled|Running|Canceling|Finished"),
            "health": _str("Unknown|Complete|Incomplete|Canceled"),
            "device_type": _str("device type name"),
            "submitter": _str("username"),
            "ordering": _str("e.g. -submit_time"),
            "limit": _str("page size"),
            "offset": _str("page offset"),
        }),
    },
    {
        "name": "lava_get_job",
        "description": "Get details of a single LAVA job by id.",
        "inputSchema": _schema({"job_id": _str("job id")}, ["job_id"]),
    },
    {
        "name": "lava_job_logs",
        "description": "Fetch log lines for a job, optionally starting at a given line offset.",
        "inputSchema": _schema({
            "job_id": _str("job id"),
            "start": _str("line offset to start from, default 0"),
        }, ["job_id"]),
    },
    {
        "name": "lava_submit_job",
        "description": "Submit a new LAVA job. definition must be a complete LAVA job YAML string.",
        "inputSchema": _schema({"definition": _str("full job definition YAML")}, ["definition"]),
    },
    {
        "name": "lava_cancel_job",
        "description": "Cancel a running or queued LAVA job.",
        "inputSchema": _schema({"job_id": _str("job id")}, ["job_id"]),
    },
    {
        "name": "lava_list_devices",
        "description": "List LAVA devices. Optional filters: device_type, health, state.",
        "inputSchema": _schema({
            "device_type": _str("device type name"),
            "health": _str("Good|Unknown|Looping|Bad|Maintenance|Retired"),
            "state": _str("Idle|Reserved|Running"),
        }),
    },
    {
        "name": "lava_get_device",
        "description": "Get details of a single device by hostname.",
        "inputSchema": _schema({"hostname": _str("device hostname")}, ["hostname"]),
    },
    {
        "name": "lava_raw_request",
        "description": (
            "Escape hatch: raw REST call under /api/v0.2/. Use only when no other tool covers "
            "the need. method: GET|POST|PUT. path: relative path under /api/v0.2/, e.g. 'devicetypes/'."
        ),
        "inputSchema": _schema({
            "method": _str("GET, POST, or PUT"),
            "path": _str("path relative to /api/v0.2/, e.g. 'devicetypes/'"),
            "query": _str("optional JSON object of query params, as a JSON string"),
            "body": _str("optional JSON body, as a JSON string"),
        }, ["method", "path"]),
    },
]


def call_tool(client: LavaClient, name: str, args: dict | None) -> tuple[str, bool]:
    args = args or {}

    if name == "lava_list_jobs":
        q = {k: args.get(k, "") for k in
             ("state", "health", "device_type", "submitter", "ordering", "limit", "offset")}
        return format_result(*client.do("GET", "/jobs/", q))

    if name == "lava_get_job":
        job_id = args.get("job_id", "")
        if not job_id:
            return "error: job_id required", True
        return format_result(*client.do("GET", f"/jobs/{job_id}/"))

    if name == "lava_job_logs":
        job_id = args.get("job_id", "")
        if not job_id:
            return "error: job_id required", True
        return format_result(*client.do("GET", f"/jobs/{job_id}/logs/", {"start": args.get("start", "")}))

    if name == "lava_submit_job":
        definition = args.get("definition", "")
        if not definition:
            return "error: definition required", True
        return format_result(*client.do("POST", "/jobs/", None, {"definition": definition}))

    if name == "lava_cancel_job":
        job_id = args.get("job_id", "")
        if not job_id:
            return "error: job_id required", True
        return format_result(*client.do("POST", f"/jobs/{job_id}/cancel/", None, {}))

    if name == "lava_list_devices":
        q = {k: args.get(k, "") for k in ("device_type", "health", "state")}
        return format_result(*client.do("GET", "/devices/", q))

    if name == "lava_get_device":
        hostname = args.get("hostname", "")
        if not hostname:
            return "error: hostname required", True
        return format_result(*client.do("GET", f"/devices/{hostname}/"))

    if name == "lava_raw_request":
        method = (args.get("method") or "").upper()
        path = args.get("path", "")
        if method not in ("GET", "POST", "PUT"):
            return "error: method must be GET, POST, or PUT", True
        if not path:
            return "error: path required", True
        query = None
        if args.get("query"):
            try:
                query = json.loads(args["query"])
            except (json.JSONDecodeError, TypeError):
                query = None
        body = None
        if args.get("body"):
            try:
                body = json.loads(args["body"])
            except (json.JSONDecodeError, TypeError):
                body = None
        return format_result(*client.do(method, path, query, body))

    return f"error: unknown tool {name}", True
