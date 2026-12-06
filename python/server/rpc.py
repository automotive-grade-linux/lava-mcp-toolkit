# SPDX-License-Identifier: Apache-2.0
# Copyright 2026 lava-toolkit contributors

"""Multi-user JSON-RPC / MCP method dispatch."""
from __future__ import annotations

import json

from lava_client import LavaClient
from prompts import INSTRUCTIONS, PROMPTS, get_prompt
from tools import READ, TOOLS, call_tool, _schema

SERVER_NAME = "lava-mcp-server"
SERVER_VERSION = "0.1.0"

WHOAMI_TOOL = {
    "name": "lava_whoami",
    "description": "Return the LAVA identity (name and instance URL, never the token) that this caller's MCP token is mapped to.",
    "inputSchema": _schema({}),
    "annotations": READ,
}

SERVER_TOOLS = [WHOAMI_TOOL] + TOOLS


def call_tool_as_user(user: dict, name: str, args: dict | None) -> tuple[str, bool]:
    """Adds the identity-aware lava_whoami tool on top of the shared dispatch."""
    if name == "lava_whoami":
        return json.dumps({"mcp_name": user["name"], "lava_url": user["lava_url"]}, separators=(",", ":"), sort_keys=True), False
    client = LavaClient(user["lava_url"], user["lava_token"])
    return call_tool(client, name, args)


def handle_rpc(user: dict, req: dict) -> tuple[dict | None, dict | None]:
    method = req.get("method")

    if method == "initialize":
        return {
            "protocolVersion": "2024-11-05",
            "capabilities": {"tools": {}, "prompts": {}},
            "instructions": INSTRUCTIONS,
            "serverInfo": {"name": SERVER_NAME, "version": SERVER_VERSION},
        }, None

    if method == "tools/list":
        return {"tools": SERVER_TOOLS}, None

    if method == "tools/call":
        params = req.get("params") or {}
        name = params.get("name", "")
        arguments = params.get("arguments") or {}
        text, is_err = call_tool_as_user(user, name, arguments)
        return {
            "content": [{"type": "text", "text": text}],
            "isError": is_err,
        }, None

    if method == "prompts/list":
        return {"prompts": PROMPTS}, None

    if method == "prompts/get":
        params = req.get("params") or {}
        prompt = get_prompt(params.get("name", ""), params.get("arguments"))
        if prompt is None:
            return None, {"code": -32602, "message": f"unknown prompt: {params.get('name', '')}"}
        return prompt, None

    if method == "ping":
        return {}, None

    return None, {"code": -32601, "message": f"method not found: {method}"}
