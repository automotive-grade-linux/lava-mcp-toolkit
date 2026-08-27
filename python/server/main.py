#!/usr/bin/env python3
# SPDX-License-Identifier: Apache-2.0
# Copyright 2026 lava-toolkit contributors

"""
lava-mcp-server: MCP (Model Context Protocol) server, HTTP transport, stdlib only.

Multi-tenant: each caller authenticates with its own MCP token (Bearer); the
server maps that token to a LAVA user/token via `users.json` and uses those
credentials for the backend call. LAVA tokens never reach the caller/model.

Env:
  LAVA_MCP_USERS_FILE  path to JSON mapping file (default: ./users.json)
  LAVA_MCP_ADDR        listen address, host:port (default: 127.0.0.1:8787)

Run:   python3 main.py
Test:  python3 -m unittest discover -v

No third-party dependencies -- only the Python standard library.
"""
import json
import logging
import os
import sys
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer

from rpc import handle_rpc
from users import load_user_store

logging.basicConfig(level=logging.INFO, format="%(asctime)s %(message)s", stream=sys.stderr)
log = logging.getLogger("lava-mcp-server")


def bearer_token(auth_header: str | None) -> str | None:
    """Extract a bearer token from an Authorization header value.

    Pure string function, easy to unit test without spinning up a server.
    """
    if not auth_header:
        return None
    prefix = "Bearer "
    if auth_header.startswith(prefix):
        token = auth_header[len(prefix):].strip()
        return token or None
    return None


class Handler(BaseHTTPRequestHandler):
    store = None  # set on the class before serving

    def log_message(self, fmt, *args):
        log.info("%s - %s", self.address_string(), fmt % args)

    def do_GET(self):
        if self.path == "/healthz":
            self._send(200, b"ok", content_type="text/plain")
            return
        self._send(404, b"not found", content_type="text/plain")

    def do_POST(self):
        if self.path != "/mcp":
            self._send(404, b"not found", content_type="text/plain")
            return

        token = bearer_token(self.headers.get("Authorization"))
        if not token:
            self.send_response(401)
            self.send_header("WWW-Authenticate", 'Bearer realm="lava-mcp"')
            self.send_header("Content-Type", "text/plain")
            self.end_headers()
            self.wfile.write(b"missing bearer token")
            return

        user = self.store.lookup(token)
        if user is None:
            log.info("auth reject: unknown mcp token from %s", self.address_string())
            self._send(401, b"invalid token", content_type="text/plain")
            return

        length = int(self.headers.get("Content-Length", 0))
        raw = self.rfile.read(length) if length else b""
        try:
            req = json.loads(raw.decode("utf-8"))
        except json.JSONDecodeError:
            self._send(400, b"invalid json-rpc", content_type="text/plain")
            return

        result, err = handle_rpc(user, req)
        resp = {"jsonrpc": "2.0", "id": req.get("id")}
        if err is not None:
            resp["error"] = err
        else:
            resp["result"] = result

        if req.get("method") == "tools/call":
            name = (req.get("params") or {}).get("name", "")
            log.info("call user=%s tool=%s", user["name"], name)

        self._send(200, json.dumps(resp).encode("utf-8"))

    def _send(self, status: int, body: bytes, content_type: str = "application/json"):
        self.send_response(status)
        self.send_header("Content-Type", content_type)
        self.send_header("Content-Length", str(len(body)))
        self.end_headers()
        self.wfile.write(body)


def main():
    users_file = os.environ.get("LAVA_MCP_USERS_FILE", "users.json")
    try:
        store = load_user_store(users_file)
    except (OSError, ValueError, json.JSONDecodeError) as e:
        print(f"lava-mcp-server: {e}", file=sys.stderr)
        sys.exit(1)

    addr = os.environ.get("LAVA_MCP_ADDR", "127.0.0.1:8787")
    host, _, port_s = addr.rpartition(":")
    host = host or "127.0.0.1"
    port = int(port_s)

    Handler.store = store
    httpd = ThreadingHTTPServer((host, port), Handler)
    log.info("lava-mcp-server listening on %s:%s (users file: %s)", host, port, users_file)
    try:
        httpd.serve_forever()
    except KeyboardInterrupt:
        pass


if __name__ == "__main__":
    main()
