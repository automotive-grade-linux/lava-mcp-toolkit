# SPDX-License-Identifier: Apache-2.0
# Copyright 2026 lava-toolkit contributors

import json
import tempfile
import threading
import unittest
import urllib.request
import urllib.error
import os

from users import parse_user_mappings, load_user_store, UserStore
from rpc import handle_rpc, call_tool_as_user
from main import bearer_token, Handler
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


if __name__ == "__main__":
    unittest.main()
