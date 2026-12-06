# SPDX-License-Identifier: Apache-2.0
# Copyright 2026 lava-toolkit contributors

import json
import tempfile
import threading
import unittest
import urllib.request
import urllib.error
import os

from unittest.mock import patch
from lava_client import LavaClient
from users import parse_user_mappings, load_user_store, UserStore
from rpc import handle_rpc, call_tool_as_user
from main import bearer_token, Handler, MAX_BODY_BYTES
from http.server import ThreadingHTTPServer


class TestParseUserMappings(unittest.TestCase):
    def test_valid_multi_user(self):
        raw = json.dumps([
            {"mcp_token": "tok-u1", "name": "MCPUser1", "lava_url": "https://lava.example.org", "lava_token": "L1"},
            {"mcp_token": "tok-u2", "name": "MCPUser2", "lava_url": "https://lava.example.org", "lava_token": "L1"},
            {"mcp_token": "tok-u3", "name": "MCPUser3", "lava_url": "https://lava.example.org", "lava_token": "L2"},
        ])
        m = parse_user_mappings(raw)
        self.assertEqual(len(m), 3)
        self.assertEqual(m["tok-u1"]["lava_token"], m["tok-u2"]["lava_token"])
        self.assertNotEqual(m["tok-u3"]["lava_token"], m["tok-u1"]["lava_token"])

    def test_rejects_missing_fields(self):
        raw = json.dumps([{"mcp_token": "tok", "name": "X"}])
        with self.assertRaises(ValueError):
            parse_user_mappings(raw)

    def test_rejects_invalid_json(self):
        with self.assertRaises(json.JSONDecodeError):
            parse_user_mappings("not json")


class TestUserStore(unittest.TestCase):
    def test_reload_and_lookup(self):
        with tempfile.NamedTemporaryFile("w", suffix=".json", delete=False) as f:
            f.write(json.dumps([{"mcp_token": "abc", "name": "Test", "lava_url": "https://x", "lava_token": "y"}]))
            path = f.name
        try:
            store = load_user_store(path)
            u = store.lookup("abc")
            self.assertIsNotNone(u)
            self.assertEqual(u["name"], "Test")
            self.assertIsNone(store.lookup("does-not-exist"))
        finally:
            os.unlink(path)


class TestBearerToken(unittest.TestCase):
    def test_valid(self):
        self.assertEqual(bearer_token("Bearer abc123"), "abc123")

    def test_missing_prefix(self):
        self.assertIsNone(bearer_token("abc123"))

    def test_none_header(self):
        self.assertIsNone(bearer_token(None))

    def test_empty_token_after_prefix(self):
        self.assertIsNone(bearer_token("Bearer "))


class TestCallToolAsUser(unittest.TestCase):
    def test_whoami_never_leaks_token(self):
        user = {"name": "MCPUser1", "lava_url": "https://lava.example.org", "lava_token": "super-secret"}
        text, is_err = call_tool_as_user(user, "lava_whoami", {})
        self.assertFalse(is_err)
        self.assertNotIn("super-secret", text)
        parsed = json.loads(text)
        self.assertEqual(parsed["mcp_name"], "MCPUser1")
        self.assertEqual(parsed["lava_url"], "https://lava.example.org")


class TestHandleRPC(unittest.TestCase):
    def test_tools_list_includes_whoami(self):
        user = {"name": "X", "lava_url": "https://unused.invalid", "lava_token": "t"}
        result, err = handle_rpc(user, {"method": "tools/list"})
        self.assertIsNone(err)
        names = [t["name"] for t in result["tools"]]
        self.assertIn("lava_whoami", names)

    def test_unknown_method(self):
        user = {"name": "X", "lava_url": "https://unused.invalid", "lava_token": "t"}
        result, err = handle_rpc(user, {"method": "bogus"})
        self.assertIsNone(result)
        self.assertEqual(err["code"], -32601)


class TestHTTPIntegration(unittest.TestCase):
    """Spins up the real ThreadingHTTPServer on an ephemeral port -- this is
    the one integration-style test; everything else above is a pure unit
    test with no sockets involved."""

    @classmethod
    def setUpClass(cls):
        with tempfile.NamedTemporaryFile("w", suffix=".json", delete=False) as f:
            f.write(json.dumps([
                {"mcp_token": "tok-u1", "name": "MCPUser1", "lava_url": "https://a.invalid", "lava_token": "L1"},
                {"mcp_token": "tok-u3", "name": "MCPUser3", "lava_url": "https://b.invalid", "lava_token": "L2"},
            ]))
            cls.users_path = f.name

        Handler.store = load_user_store(cls.users_path)
        cls.httpd = ThreadingHTTPServer(("127.0.0.1", 0), Handler)
        cls.port = cls.httpd.server_address[1]
        cls.thread = threading.Thread(target=cls.httpd.serve_forever, daemon=True)
        cls.thread.start()

    @classmethod
    def tearDownClass(cls):
        cls.httpd.shutdown()
        cls.httpd.server_close()
        os.unlink(cls.users_path)

    def _post(self, path, body, token=None):
        headers = {"Content-Type": "application/json"}
        if token:
            headers["Authorization"] = f"Bearer {token}"
        req = urllib.request.Request(
            f"http://127.0.0.1:{self.port}{path}",
            data=json.dumps(body).encode(),
            headers=headers,
            method="POST",
        )
        try:
            with urllib.request.urlopen(req) as resp:
                return resp.status, json.loads(resp.read())
        except urllib.error.HTTPError as e:
            return e.code, None

    def test_healthz(self):
        with urllib.request.urlopen(f"http://127.0.0.1:{self.port}/healthz") as resp:
            self.assertEqual(resp.status, 200)

    def test_missing_token_rejected(self):
        status, _ = self._post("/mcp", {"jsonrpc": "2.0", "id": 1, "method": "tools/list"})
        self.assertEqual(status, 401)

    def test_unknown_token_rejected(self):
        status, _ = self._post("/mcp", {"jsonrpc": "2.0", "id": 1, "method": "tools/list"}, token="nope")
        self.assertEqual(status, 401)

    def test_each_mcp_user_gets_its_own_lava_identity(self):
        body = {
            "jsonrpc": "2.0", "id": 1, "method": "tools/call",
            "params": {"name": "lava_whoami", "arguments": {}},
        }
        status1, resp1 = self._post("/mcp", body, token="tok-u1")
        status3, resp3 = self._post("/mcp", body, token="tok-u3")
        self.assertEqual(status1, 200)
        self.assertEqual(status3, 200)
        who1 = json.loads(resp1["result"]["content"][0]["text"])
        who3 = json.loads(resp3["result"]["content"][0]["text"])
        self.assertEqual(who1["lava_url"], "https://a.invalid")
        self.assertEqual(who3["lava_url"], "https://b.invalid")


def _request(port, method, path, headers=None, body=None):
    """One raw HTTP request via http.client (urllib refuses to send some of
    the malformed requests these tests need). Returns (status, headers, body)."""
    import http.client
    conn = http.client.HTTPConnection("127.0.0.1", port, timeout=5)
    try:
        conn.request(method, path, body=body, headers=headers or {})
        resp = conn.getresponse()
        return resp.status, dict(resp.getheaders()), resp.read()
    finally:
        conn.close()


class TestRoutingAndInputHardening(unittest.TestCase):
    """Parity with rust/server: 405 on known routes, 400/413 on bad bodies,
    WWW-Authenticate on 401. Real server on an ephemeral port."""

    @classmethod
    def setUpClass(cls):
        with tempfile.NamedTemporaryFile("w", suffix=".json", delete=False) as f:
            f.write(json.dumps([{"mcp_token": "tok", "name": "U", "lava_url": "https://a.invalid", "lava_token": "L"}]))
            cls.users_path = f.name
        Handler.store = load_user_store(cls.users_path)
        Handler.reload_token = None
        cls.httpd = ThreadingHTTPServer(("127.0.0.1", 0), Handler)
        cls.port = cls.httpd.server_address[1]
        threading.Thread(target=cls.httpd.serve_forever, daemon=True).start()

    @classmethod
    def tearDownClass(cls):
        cls.httpd.shutdown()
        cls.httpd.server_close()
        os.unlink(cls.users_path)

    AUTH = {"Authorization": "Bearer tok"}

    def test_get_mcp_is_405(self):
        status, _, _ = _request(self.port, "GET", "/mcp")
        self.assertEqual(status, 405)

    def test_unknown_path_is_404(self):
        status, _, _ = _request(self.port, "GET", "/nope")
        self.assertEqual(status, 404)

    def test_401_has_www_authenticate(self):
        status, headers, _ = _request(self.port, "POST", "/mcp", body=b"{}")
        self.assertEqual(status, 401)
        self.assertIn("Bearer", headers.get("WWW-Authenticate", ""))

    def test_non_object_json_is_400(self):
        status, _, _ = _request(self.port, "POST", "/mcp", self.AUTH, b"[1,2]")
        self.assertEqual(status, 400)

    def test_garbage_json_is_400(self):
        status, _, _ = _request(self.port, "POST", "/mcp", self.AUTH, b"\xff\xfe not json")
        self.assertEqual(status, 400)

    def test_bad_content_length_is_400(self):
        status, _, _ = _request(self.port, "POST", "/mcp", dict(self.AUTH, **{"Content-Length": "abc"}))
        self.assertEqual(status, 400)

    def test_oversize_body_is_413_without_reading_it(self):
        headers = dict(self.AUTH, **{"Content-Length": str(MAX_BODY_BYTES + 1)})
        status, _, _ = _request(self.port, "POST", "/mcp", headers)
        self.assertEqual(status, 413)


class TestAdminReload(unittest.TestCase):
    """POST /admin/reload: off by default, token-gated, keeps the old mapping
    when users.json is bad. Parity with rust/server."""

    SECRET = "reload-secret"

    def setUp(self):
        with tempfile.NamedTemporaryFile("w", suffix=".json", delete=False) as f:
            f.write(json.dumps([{"mcp_token": "old", "name": "Old", "lava_url": "https://a.invalid", "lava_token": "L"}]))
            self.users_path = f.name
        Handler.store = load_user_store(self.users_path)
        Handler.reload_token = self.SECRET
        self.httpd = ThreadingHTTPServer(("127.0.0.1", 0), Handler)
        self.port = self.httpd.server_address[1]
        threading.Thread(target=self.httpd.serve_forever, daemon=True).start()

    def tearDown(self):
        Handler.reload_token = None
        self.httpd.shutdown()
        self.httpd.server_close()
        os.unlink(self.users_path)

    def _reload(self, token=SECRET, method="POST"):
        headers = {"Authorization": f"Bearer {token}"} if token else {}
        return _request(self.port, method, "/admin/reload", headers)

    def test_disabled_without_token_looks_like_404(self):
        Handler.reload_token = None
        status, _, _ = self._reload()
        self.assertEqual(status, 404)

    def test_non_post_is_405(self):
        self.assertEqual(self._reload(method="GET")[0], 405)

    def test_missing_and_wrong_token_are_401(self):
        self.assertEqual(self._reload(token=None)[0], 401)
        self.assertEqual(self._reload(token="wrong")[0], 401)

    def test_reload_picks_up_new_user_without_restart(self):
        with open(self.users_path, "w") as f:
            json.dump([
                {"mcp_token": "old", "name": "Old", "lava_url": "https://a.invalid", "lava_token": "L"},
                {"mcp_token": "new", "name": "New", "lava_url": "https://b.invalid", "lava_token": "M"},
            ], f)
        status, _, body = self._reload()
        self.assertEqual(status, 200)
        self.assertEqual(json.loads(body), {"reloaded": True, "user_count": 2})
        self.assertIsNotNone(Handler.store.lookup("new"))

    def test_bad_edit_keeps_previous_mapping(self):
        with open(self.users_path, "w") as f:
            f.write("not json")
        status, _, body = self._reload()
        self.assertEqual(status, 500)
        self.assertFalse(json.loads(body)["reloaded"])
        self.assertIsNotNone(Handler.store.lookup("old"))


class TestLavaClientSafety(unittest.TestCase):
    """Parity with the Rust client: no redirects, body cap, token scrub.
    Uses a real loopback HTTP server, not mocks, because the redirect
    behavior lives inside urllib."""

    def _serve(self, handler_cls):
        import http.server, threading
        httpd = http.server.HTTPServer(("127.0.0.1", 0), handler_cls)
        threading.Thread(target=httpd.serve_forever, daemon=True).start()
        self.addCleanup(httpd.server_close)
        self.addCleanup(httpd.shutdown)
        return httpd.server_address[1]

    def test_redirect_is_not_followed_and_token_not_forwarded(self):
        import http.server
        seen = []

        class Target(http.server.BaseHTTPRequestHandler):
            def do_GET(self):
                seen.append(self.headers.get("Authorization"))
                self.send_response(200); self.send_header("Content-Length", "0"); self.end_headers()
            def log_message(self, *a): pass

        target_port = self._serve(Target)

        class Redirector(http.server.BaseHTTPRequestHandler):
            def do_GET(self):
                self.send_response(302)
                self.send_header("Location", f"http://127.0.0.1:{target_port}/steal")
                self.send_header("Content-Length", "0"); self.end_headers()
            def log_message(self, *a): pass

        port = self._serve(Redirector)
        status, _, err = LavaClient(f"http://127.0.0.1:{port}", "secret").do("GET", "/jobs/")
        self.assertIsNone(err)
        self.assertEqual(status, 302)
        self.assertEqual(seen, [], "redirect target must never be contacted")

    def test_body_is_capped(self):
        import http.server, lava_client

        class Big(http.server.BaseHTTPRequestHandler):
            def do_GET(self):
                body = b"x" * 1000
                self.send_response(200); self.send_header("Content-Length", str(len(body))); self.end_headers()
                self.wfile.write(body)
            def log_message(self, *a): pass

        port = self._serve(Big)
        with patch.object(lava_client, "MAX_BODY_BYTES", 10):
            _, text, _ = LavaClient(f"http://127.0.0.1:{port}", "t").do("GET", "/jobs/")
        self.assertEqual(len(text), 10)

    def test_transport_error_is_scrubbed_of_token(self):
        client = LavaClient("https://lava.example.org", "s3cret")
        with patch.object(client, "_urlopen", side_effect=RuntimeError("bad header Token s3cret")):
            status, _, err = client.do("GET", "/jobs/")
        self.assertEqual(status, 0)
        self.assertNotIn("s3cret", err)
        self.assertIn("<redacted>", err)


if __name__ == "__main__":
    unittest.main()
