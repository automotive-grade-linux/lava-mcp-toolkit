# SPDX-License-Identifier: Apache-2.0
# Copyright 2026 lava-toolkit contributors

import json
import unittest
from unittest.mock import MagicMock, patch

from lava_client import LavaClient, build_url, format_result
from tools import call_tool
from rpc import handle_rpc


class TestBuildURL(unittest.TestCase):
    def test_no_query(self):
        self.assertEqual(
            build_url("https://lava.example.org/", "jobs/"),
            "https://lava.example.org/api/v0.2/jobs/",
        )

    def test_trims_trailing_slashes(self):
        got = build_url("https://lava.example.org///", "/devices/")
        self.assertTrue(got.startswith("https://lava.example.org/api/v0.2/devices/"))

    def test_drops_empty_query_values(self):
        got = build_url("https://lava.example.org", "/jobs/", {"state": "", "health": "Complete"})
        self.assertNotIn("state=", got)
        self.assertIn("health=Complete", got)


class TestFormatResult(unittest.TestCase):
    def test_network_error(self):
        text, is_err = format_result(0, "", "boom")
        self.assertTrue(is_err)
        self.assertIn("boom", text)

    def test_http_error_status(self):
        _, is_err = format_result(404, "not found", None)
        self.assertTrue(is_err)

    def test_http_success_status(self):
        text, is_err = format_result(200, '{"ok":true}', None)
        self.assertFalse(is_err)
        self.assertIn("HTTP 200", text)


def _fake_response(status: int, body: str):
    """Build a context-manager mock that mimics urllib's response object."""
    resp = MagicMock()
    resp.status = status
    resp.read.return_value = body.encode("utf-8")
    resp.__enter__.return_value = resp
    resp.__exit__.return_value = False
    return resp


class TestLavaClientDo(unittest.TestCase):
    def test_sends_auth_header_and_path(self):
        client = LavaClient("https://lava.example.org", "secret-token")
        with patch.object(client, "_urlopen", return_value=_fake_response(200, '{"count":0}')) as mock_open:
            status, text, err = client.do("GET", "/jobs/")
        self.assertEqual(status, 200)
        self.assertIsNone(err)
        req = mock_open.call_args[0][0]
        self.assertEqual(req.get_header("Authorization"), "Token secret-token")
        self.assertTrue(req.full_url.endswith("/api/v0.2/jobs/"))

    def test_sends_json_body_on_post(self):
        client = LavaClient("https://lava.example.org", "tok")
        with patch.object(client, "_urlopen", return_value=_fake_response(201, "")) as mock_open:
            status, _, _ = client.do("POST", "/jobs/", None, {"definition": "job: yaml"})
        self.assertEqual(status, 201)
        req = mock_open.call_args[0][0]
        self.assertEqual(req.get_header("Content-type"), "application/json")
        self.assertEqual(json.loads(req.data), {"definition": "job: yaml"})


class TestCallTool(unittest.TestCase):
    def test_missing_required_arg(self):
        client = LavaClient("https://unused.invalid", "tok")
        text, is_err = call_tool(client, "lava_get_job", {})
        self.assertTrue(is_err)
        self.assertIn("job_id required", text)

    def test_unknown_tool(self):
        client = LavaClient("https://unused.invalid", "tok")
        text, is_err = call_tool(client, "not_a_real_tool", {})
        self.assertTrue(is_err)
        self.assertIn("unknown tool", text)

    def test_list_jobs_builds_filter_query(self):
        client = LavaClient("https://lava.example.org", "tok")
        with patch.object(client, "_urlopen", return_value=_fake_response(200, "[]")) as mock_open:
            _, is_err = call_tool(client, "lava_list_jobs", {"health": "Incomplete", "device_type": "qemux86-64"})
        self.assertFalse(is_err)
        url = mock_open.call_args[0][0].full_url
        self.assertIn("health=Incomplete", url)
        self.assertIn("device_type=qemux86-64", url)

    def test_raw_request_rejects_bad_method(self):
        client = LavaClient("https://unused.invalid", "tok")
        _, is_err = call_tool(client, "lava_raw_request", {"method": "DELETE", "path": "jobs/1/"})
        self.assertTrue(is_err)

    def test_submit_job_posts_definition(self):
        client = LavaClient("https://lava.example.org", "tok")
        with patch.object(client, "_urlopen", return_value=_fake_response(201, '{"job_ids":["123"]}')) as mock_open:
            text, is_err = call_tool(client, "lava_submit_job", {"definition": "device_type: qemu"})
        self.assertFalse(is_err)
        req = mock_open.call_args[0][0]
        self.assertEqual(json.loads(req.data), {"definition": "device_type: qemu"})


class TestHandleRPC(unittest.TestCase):
    def test_initialize(self):
        client = LavaClient("https://unused.invalid", "tok")
        result, err = handle_rpc(client, {"method": "initialize"})
        self.assertIsNone(err)
        self.assertEqual(result["protocolVersion"], "2024-11-05")

    def test_tools_list(self):
        client = LavaClient("https://unused.invalid", "tok")
        result, err = handle_rpc(client, {"method": "tools/list"})
        self.assertIsNone(err)
        self.assertGreater(len(result["tools"]), 0)

    def test_unknown_method(self):
        client = LavaClient("https://unused.invalid", "tok")
        result, err = handle_rpc(client, {"method": "bogus/method"})
        self.assertIsNone(result)
        self.assertEqual(err["code"], -32601)

    def test_tools_call_routes_to_call_tool(self):
        client = LavaClient("https://lava.example.org", "tok")
        with patch.object(client, "_urlopen", return_value=_fake_response(200, '{"hostname":"x"}')):
            result, err = handle_rpc(client, {
                "method": "tools/call",
                "params": {"name": "lava_get_device", "arguments": {"hostname": "x"}},
            })
        self.assertIsNone(err)
        self.assertFalse(result["isError"])


class TestLavaClientSafety(unittest.TestCase):
    """Parity with the Rust client: no redirects, body cap, token scrub.
    Uses a real loopback HTTP server, not mocks, because the redirect
    behavior lives inside urllib."""

    def _serve(self, handler_cls):
        """Start an HTTP server with handler_cls on an ephemeral port, register cleanup, return the port."""
        import http.server, threading
        httpd = http.server.HTTPServer(("127.0.0.1", 0), handler_cls)
        threading.Thread(target=httpd.serve_forever, daemon=True).start()
        self.addCleanup(httpd.server_close)
        self.addCleanup(httpd.shutdown)
        return httpd.server_address[1]

    def test_redirect_is_not_followed_and_token_not_forwarded(self):
        """A 302 is returned as a result and the redirect target is never contacted, so the Authorization header cannot leak to another host."""
        import http.server
        seen = []

        class Target(http.server.BaseHTTPRequestHandler):
            """Redirect destination: records the Authorization header it receives."""
            def do_GET(self):
                """Record the header, answer 200."""
                seen.append(self.headers.get("Authorization"))
                self.send_response(200); self.send_header("Content-Length", "0"); self.end_headers()
            def log_message(self, *a):
                """Silence per-request logging in test output."""

        target_port = self._serve(Target)

        class Redirector(http.server.BaseHTTPRequestHandler):
            """The server under test: answers every GET with a 302 to Target."""
            def do_GET(self):
                """Redirect to the Target server."""
                self.send_response(302)
                self.send_header("Location", f"http://127.0.0.1:{target_port}/steal")
                self.send_header("Content-Length", "0"); self.end_headers()
            def log_message(self, *a):
                """Silence per-request logging in test output."""

        port = self._serve(Redirector)
        status, _, err = LavaClient(f"http://127.0.0.1:{port}", "secret").do("GET", "/jobs/")
        self.assertIsNone(err)
        self.assertEqual(status, 302)
        self.assertEqual(seen, [], "redirect target must never be contacted")

    def test_body_is_capped(self):
        """With MAX_BODY_BYTES patched to 10, a 1000-byte response is read as only 10 bytes."""
        import http.server, lava_client

        class Big(http.server.BaseHTTPRequestHandler):
            """Serves a 1000-byte body, larger than the patched cap."""
            def do_GET(self):
                """Answer 200 with 1000 'x' bytes."""
                body = b"x" * 1000
                self.send_response(200); self.send_header("Content-Length", str(len(body))); self.end_headers()
                self.wfile.write(body)
            def log_message(self, *a):
                """Silence per-request logging in test output."""

        port = self._serve(Big)
        with patch.object(lava_client, "MAX_BODY_BYTES", 10):
            _, text, _ = LavaClient(f"http://127.0.0.1:{port}", "t").do("GET", "/jobs/")
        self.assertEqual(len(text), 10)

    def test_transport_error_is_scrubbed_of_token(self):
        """A transport error that mentions the token is returned with the token replaced by <redacted>."""
        client = LavaClient("https://lava.example.org", "s3cret")
        with patch.object(client, "_urlopen", side_effect=RuntimeError("bad header Token s3cret")):
            status, _, err = client.do("GET", "/jobs/")
        self.assertEqual(status, 0)
        self.assertNotIn("s3cret", err)
        self.assertIn("<redacted>", err)


if __name__ == "__main__":
    unittest.main()
