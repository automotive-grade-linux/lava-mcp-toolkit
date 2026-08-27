# SPDX-License-Identifier: Apache-2.0
# Copyright 2026 lava-toolkit contributors

"""JSON-RPC / MCP method dispatch, independent of the stdio transport loop."""
from __future__ import annotations

from lava_client import LavaClient
from tools import TOOLS, call_tool

SERVER_NAME = "lava-mcp-stdio"
SERVER_VERSION = "0.1.0"


def handle_rpc(client: LavaClient, req: dict) -> tuple[dict | None, dict | None]:
    """Dispatch one already-parsed JSON-RPC request. Returns (result, error)."""
    method = req.get("method")

    if method == "initialize":
        return {
            "protocolVersion": "2024-11-05",
            "capabilities": {"tools": {}},
            "serverInfo": {"name": SERVER_NAME, "version": SERVER_VERSION},
        }, None

    if method == "tools/list":
        return {"tools": TOOLS}, None

    if method == "tools/call":
        params = req.get("params") or {}
        name = params.get("name", "")
        arguments = params.get("arguments") or {}
        text, is_err = call_tool(client, name, arguments)
        return {
            "content": [{"type": "text", "text": text}],
            "isError": is_err,
        }, None

    if method == "ping":
        return {}, None

    return None, {"code": -32601, "message": f"method not found: {method}"}
