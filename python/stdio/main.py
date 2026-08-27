#!/usr/bin/env python3
# SPDX-License-Identifier: Apache-2.0
# Copyright 2026 lava-toolkit contributors

"""
lava-mcp-stdio: MCP (Model Context Protocol) server, stdio transport, stdlib only.

Single identity per process: one LAVA user/token, taken from the environment.
The OS process boundary is the auth boundary. For multiple independent MCP
users mapped to possibly-different LAVA users behind one shared,
network-reachable server, use the sibling `server` variant instead.

Env:
  LAVA_URL    e.g. https://lava.automotivelinux.org   (required)
  LAVA_TOKEN  API token created in the LAVA web UI     (required)

Run:   python3 main.py
Test:  python3 -m unittest discover -v

No third-party dependencies -- only the Python standard library.
"""
import json
import os
import sys

from lava_client import LavaClient
from rpc import handle_rpc


def main():
    base = os.environ.get("LAVA_URL")
    token = os.environ.get("LAVA_TOKEN")
    if not base or not token:
        print("lava-mcp-stdio: LAVA_URL and LAVA_TOKEN must be set in the environment", file=sys.stderr)
        sys.exit(1)

    client = LavaClient(base, token)

    for line in sys.stdin:
        line = line.strip()
        if not line:
            continue
        try:
            req = json.loads(line)
        except json.JSONDecodeError:
            continue

        if req.get("method") == "notifications/initialized":
            continue  # no response for notifications
        if "id" not in req:
            continue  # any other notification: no response

        result, err = handle_rpc(client, req)

        resp = {"jsonrpc": "2.0", "id": req["id"]}
        if err is not None:
            resp["error"] = err
        else:
            resp["result"] = result

        sys.stdout.write(json.dumps(resp) + "\n")
        sys.stdout.flush()


if __name__ == "__main__":
    main()
