#!/usr/bin/env python3
# SPDX-License-Identifier: Apache-2.0
# Copyright 2026 lava-toolkit contributors

"""
lava-mcp-server: MCP (Model Context Protocol) server, HTTP transport, stdlib only.

Multi-tenant: each caller authenticates with its own MCP token (Bearer); the
server maps that token to a LAVA user/token via `users.json` and uses those
credentials for the backend call. LAVA tokens never reach the caller/model.

Env:
  LAVA_MCP_USERS_FILE   path to JSON mapping file (default: ./users.json)
  LAVA_MCP_ADDR         listen address, host:port (default: 127.0.0.1:8787)
  LAVA_MCP_RELOAD_TOKEN optional; if set, enables POST /admin/reload, which
                        re-reads the users file without a restart. Unset =
                        the route answers 404, as if it did not exist.

Routes: GET /healthz, POST /mcp, POST /admin/reload (optional).

Run:   python3 main.py
Test:  python3 -m unittest discover -v

No third-party dependencies -- only the Python standard library.
"""
import hmac
import json
import logging
import os
import sys
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer

from rpc import handle_rpc
from users import load_user_store

logging.basicConfig(level=logging.INFO, format="%(asctime)s %(message)s", stream=sys.stderr)
log = logging.getLogger("lava-mcp-server")

# Largest request body accepted (bytes); bigger ones get 413 without being
# read. A job definition is a few KiB, so this is generous.
MAX_BODY_BYTES = 10 * 1024 * 1024

# Seconds a client may stall on one socket read before the connection is
# dropped, so a slow or silent client cannot hold a thread forever.
READ_TIMEOUT = 30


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
    """HTTP front end. One instance per connection (ThreadingHTTPServer).

    Flow of one request (same order as rust/server/src/handler.rs):
      1. GET /healthz                  -> 200, no auth.
      2. /admin/reload                 -> see _admin_reload.
      3. anything but /mcp             -> 404.
      4. /mcp with a method != POST    -> 405.
      5. bearer token missing/unknown  -> 401.
      6. body: bad/negative Content-Length -> 400, too big -> 413,
         not a JSON object -> 400.
      7. JSON-RPC dispatch -> 200 with the result or an RPC error.
    """

    store = None  # set on the class before serving
    reload_token = None  # None = /admin/reload disabled (404)
    timeout = READ_TIMEOUT  # socket timeout used by StreamRequestHandler

    def log_message(self, fmt, *args):
        log.info("%s - %s", self.address_string(), fmt % args)

    def _route(self):
        """Dispatch on path. Every HTTP method lands here so that a wrong
        method gets 405 on a known route instead of urllib's 501."""
        if self.path == "/healthz":
            self._send(200, b"ok", content_type="text/plain")
        elif self.path == "/admin/reload":
            self._admin_reload()
        elif self.path != "/mcp":
            self._send(404, b"not found", content_type="text/plain")
        elif self.command != "POST":
            self._send(405, b"method not allowed", content_type="text/plain")
        else:
            self._mcp()

    do_GET = do_POST = do_PUT = do_DELETE = do_PATCH = _route

    def _admin_reload(self):
        """POST /admin/reload: re-read users.json atomically.

        Disabled (404) unless LAVA_MCP_RELOAD_TOKEN is set, so a scan does
        not even learn the admin route exists. On a bad users.json the old
        mapping stays active (UserStore.reload validates before swapping).
        """
        if self.reload_token is None:
            self._send(404, b"not found", content_type="text/plain")
            return
        if self.command != "POST":
            self._send(405, b"method not allowed", content_type="text/plain")
            return
        supplied = bearer_token(self.headers.get("Authorization"))
        if not supplied:
            self._send(401, b"missing bearer token", content_type="text/plain")
            return
        # Constant-time compare: this is a secret.
        if not hmac.compare_digest(supplied.encode(), self.reload_token.encode()):
            self._send(401, b"invalid reload token", content_type="text/plain")
            return
        try:
            self.store.reload()
        except (OSError, ValueError) as e:  # JSONDecodeError is a ValueError
            self._send_json(500, {"reloaded": False, "error": str(e)})
            return
        self._send_json(200, {"reloaded": True, "user_count": len(self.store)})

    def _mcp(self):
        """POST /mcp: authenticate, parse, dispatch one JSON-RPC request."""
        token = bearer_token(self.headers.get("Authorization"))
        if not token:
            self._send(401, b"missing bearer token", content_type="text/plain")
            return

        user = self.store.lookup(token)
        if user is None:
            log.info("auth reject: unknown mcp token from %s", self.address_string())
            self._send(401, b"invalid token", content_type="text/plain")
            return

        try:
            length = int(self.headers.get("Content-Length", 0))
        except ValueError:
            length = -1
        if length < 0:
            self._send(400, b"bad content-length", content_type="text/plain")
            return
        if length > MAX_BODY_BYTES:
            self._send(413, b"payload too large", content_type="text/plain")
            return
        try:
            raw = self.rfile.read(length) if length else b""
        except OSError:  # includes the read timeout: client went silent
            return
        try:
            req = json.loads(raw.decode("utf-8"))
        except ValueError:  # JSONDecodeError and UnicodeDecodeError
            req = None
        if not isinstance(req, dict):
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

        self._send_json(200, resp)

    def _send_json(self, status: int, obj: dict):
        self._send(status, json.dumps(obj, separators=(",", ":")).encode("utf-8"))

    def _send(self, status: int, body: bytes, content_type: str = "application/json"):
        self.send_response(status)
        if status == 401:
            # RFC 7235: a 401 must say how to authenticate.
            self.send_header("WWW-Authenticate", 'Bearer realm="lava-mcp"')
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
    Handler.reload_token = os.environ.get("LAVA_MCP_RELOAD_TOKEN") or None
    if Handler.reload_token:
        log.info("POST /admin/reload enabled")
    else:
        log.info("POST /admin/reload disabled (set LAVA_MCP_RELOAD_TOKEN to enable)")
    httpd = ThreadingHTTPServer((host, port), Handler)
    log.info("lava-mcp-server listening on %s:%s (users file: %s)", host, port, users_file)
    try:
        httpd.serve_forever()
    except KeyboardInterrupt:
        pass


if __name__ == "__main__":
    main()
