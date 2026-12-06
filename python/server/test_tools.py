# SPDX-License-Identifier: Apache-2.0
# Copyright 2026 lava-toolkit contributors

"""Tests of the tool table (tools.py) and the prompts (prompts.py).

No network: a FakeClient records the requests a tool would send and plays
back canned answers, so each test states "this call becomes that request".
"""
import json
import unittest

import tools
from rpc import handle_rpc
from tools import TOOLS, call_tool


class FakeClient:
    """Stands in for LavaClient: records `do` calls, returns queued answers
    (status, text, error) and a harmless 200 once the queue is empty."""

    base_url = "https://lava.example.org"

    def __init__(self, *answers):
        """`answers` are returned in order by successive `do` calls."""
        self.answers = list(answers)
        self.calls = []

    def do(self, method, path, query=None, body=None):
        """Record the request; return the next canned answer."""
        self.calls.append((method, path, dict(query) if query else query, body))  # copy: callers reuse the dict
        return self.answers.pop(0) if self.answers else (200, "{}", None)


WRITE_TOOLS = {
    "lava_submit_job", "lava_resubmit_job", "lava_cancel_job",
    "lava_set_device_type_template", "lava_set_device_type_health_check",
    "lava_set_device_dictionary", "lava_set_device_health", "lava_set_worker_health",
    "lava_raw_request",
}


class TestToolTable(unittest.TestCase):
    """The declared tools: names, annotations, required arguments."""

    def test_names_are_unique(self):
        """Two tools with the same name would shadow each other."""
        names = [t["name"] for t in TOOLS]
        self.assertEqual(len(names), len(set(names)))

    def test_only_the_expected_tools_change_the_instance(self):
        """Exactly WRITE_TOOLS are flagged as changing LAVA; all others are read-only."""
        flagged = {t["name"] for t in TOOLS if not t["annotations"]["readOnlyHint"]}
        self.assertEqual(flagged, WRITE_TOOLS)

    def test_every_required_argument_is_declared(self):
        """A `required` entry must be a declared property, or the schema lies."""
        for t in TOOLS:
            s = t["inputSchema"]
            for key in s.get("required", []):
                self.assertIn(key, s["properties"], t["name"])

    def test_missing_required_argument_sends_nothing(self):
        """Every tool with required arguments refuses an empty call before any request."""
        for t in TOOLS:
            if t["inputSchema"].get("required"):
                c = FakeClient()
                text, is_err = call_tool(c, t["name"], {})
                self.assertTrue(is_err, t["name"])
                self.assertIn("required", text, t["name"])
                self.assertEqual(c.calls, [], t["name"])


class TestRoutes(unittest.TestCase):
    """Each plain tool becomes one exact REST request."""

    def check(self, tool, args, method, path, query=None, body=None):
        """Call `tool` and compare the single request it made (empty query values dropped)."""
        c = FakeClient()
        _, is_err = call_tool(c, tool, args)
        self.assertFalse(is_err)
        self.assertEqual(len(c.calls), 1)
        m, p, q, b = c.calls[0]
        q = {k: v for k, v in (q or {}).items() if v not in ("", None)}
        self.assertEqual((m, p, q, b), (method, path, query or {}, body))

    def test_reads(self):
        """Read tools: path and query."""
        self.check("lava_job_suites", {"job_id": "7", "limit": "5"}, "GET", "/jobs/7/suites/", {"limit": "5"})
        self.check("lava_job_results", {"job_id": 7, "result": "fail"}, "GET", "/jobs/7/tests/", {"result": "fail"})
        self.check("lava_job_metadata", {"job_id": "7"}, "GET", "/jobs/7/metadata/")
        self.check("lava_get_device_type", {"name": "qemu"}, "GET", "/devicetypes/qemu/")
        self.check("lava_device_type_template", {"name": "qemu"}, "GET", "/devicetypes/qemu/template/")
        self.check("lava_device_type_health_check", {"name": "qemu"}, "GET", "/devicetypes/qemu/health_check/")
        self.check("lava_device_dictionary", {"hostname": "d1", "render": "1"}, "GET",
                   "/devices/d1/dictionary/", {"render": "1"})
        self.check("lava_list_devices", {"worker_host": "w1", "all": "1"}, "GET", "/devices/",
                   {"worker_host": "w1", "all": "1"})
        self.check("lava_list_workers", {}, "GET", "/workers/")
        self.check("lava_worker_config", {"hostname": "w1"}, "GET", "/workers/w1/config/")
        self.check("lava_get_tag", {"id": "3"}, "GET", "/tags/3/")

    def test_jobs_queue_asks_for_submitted_jobs_oldest_first(self):
        """The queue is the Submitted jobs in submit order, narrowed by device type."""
        self.check("lava_jobs_queue", {"device_type": "qemu"}, "GET", "/jobs/",
                   {"state": "Submitted", "ordering": "submit_time", "requested_device_type": "qemu"})

    def test_writes(self):
        """Write tools: POST with the right body field names (as LAVA's REST views read them)."""
        self.check("lava_resubmit_job", {"job_id": "7"}, "POST", "/jobs/7/resubmit/", body={})
        self.check("lava_set_device_type_template", {"name": "qemu", "template": "T"}, "POST",
                   "/devicetypes/qemu/template/", body={"template": "T"})
        self.check("lava_set_device_type_health_check", {"name": "qemu", "config": "C"}, "POST",
                   "/devicetypes/qemu/health_check/", body={"config": "C"})
        self.check("lava_set_device_dictionary", {"hostname": "d1", "dictionary": "D"}, "POST",
                   "/devices/d1/dictionary/", body={"dictionary": "D"})
        self.check("lava_set_device_health", {"hostname": "d1", "health": "Bad", "reason": "r"}, "POST",
                   "/devices/d1/set_health/", body={"health": "Bad", "reason": "r"})
        self.check("lava_set_worker_health", {"hostname": "w1", "health": "Active"}, "POST",
                   "/workers/w1/set_health/", body={"health": "Active"})

    def test_validate_sends_strict_as_a_boolean(self):
        """`strict` arrives as a string from the model but LAVA wants a JSON boolean."""
        self.check("lava_validate_job", {"definition": "x: 1", "strict": "true"}, "POST",
                   "/jobs/validate/", body={"definition": "x: 1", "strict": True})

    def test_path_values_cannot_escape_their_segment(self):
        """A job id with '/' is percent-encoded, so it cannot reach another endpoint."""
        c = FakeClient()
        call_tool(c, "lava_cancel_job", {"job_id": "1/../../devices"})
        self.assertEqual(c.calls[0][1], "/jobs/1%2F..%2F..%2Fdevices/cancel/")


class TestListJobs(unittest.TestCase):
    """lava_list_jobs renames its friendly arguments to LAVA's filter names."""

    def test_filters_are_renamed(self):
        """device_type, device and submitter are not LAVA filters under those names."""
        c = FakeClient()
        call_tool(c, "lava_list_jobs", {"device_type": "qemu", "device": "qemu-01", "submitter": "bob",
                                        "state": "Finished"})
        q = c.calls[0][2]
        self.assertEqual((q["requested_device_type"], q["actual_device"], q["submitter__username"], q["state"]),
                         ("qemu", "qemu-01", "bob", "Finished"))
        self.assertNotIn("device_type", q)
        self.assertNotIn("submitter", q)

    def test_since_hours_becomes_a_timestamp_filter(self):
        """since_hours=2 adds submit_time__gt as an ISO-8601 UTC time; without it, no such filter."""
        c = FakeClient()
        call_tool(c, "lava_list_jobs", {"since_hours": "2"})
        self.assertRegex(c.calls[0][2]["submit_time__gt"], r"^\d{4}-\d\d-\d\dT\d\d:\d\d:\d\dZ$")
        call_tool(c, "lava_list_jobs", {})
        self.assertNotIn("submit_time__gt", c.calls[1][2])


class TestJobDefinition(unittest.TestCase):
    """lava_job_definition returns the `definition` field of the job."""

    def test_returns_the_yaml_text(self):
        """The text is the bare YAML, not the job JSON."""
        c = FakeClient((200, json.dumps({"id": 7, "definition": "device_type: qemu\n"}), None))
        self.assertEqual(call_tool(c, "lava_job_definition", {"job_id": "7"}), ("device_type: qemu\n", False))

    def test_http_error_is_passed_on(self):
        """A 404 is reported as the usual HTTP error result."""
        c = FakeClient((404, '{"detail":"Not found."}', None))
        text, is_err = call_tool(c, "lava_job_definition", {"job_id": "7"})
        self.assertTrue(is_err)
        self.assertIn("HTTP 404", text)

    def test_answer_without_definition_is_an_error(self):
        """A reply that is not a job must not raise."""
        c = FakeClient((200, "[]", None))
        self.assertTrue(call_tool(c, "lava_job_definition", {"job_id": "7"})[1])


class TestJobsStats(unittest.TestCase):
    """lava_jobs_stats: per-device counters from paged job lists."""

    @staticmethod
    def page(jobs, more):
        """A LAVA list answer holding `jobs` ((id, device, health) tuples)."""
        body = {"results": [{"id": i, "actual_device": d, "health": h} for i, d, h in jobs],
                "next": "x" if more else None}
        return 200, json.dumps(body), None

    def test_ranks_devices_by_failure_rate_over_pages(self):
        """Two pages are merged; Canceled jobs do not count; worst device first."""
        c = FakeClient(
            self.page([(1, "a", "Complete"), (2, "b", "Incomplete"), (3, "b", "Complete")], True),
            self.page([(4, "a", "Complete"), (5, "b", "Incomplete"), (6, "a", "Canceled"), (7, "c", "Incomplete")], False))
        text, is_err = call_tool(c, "lava_jobs_stats", {"hours": "6", "device_type": "qemu"})
        self.assertFalse(is_err)
        out = json.loads(text)
        self.assertEqual([d["device"] for d in out["devices"]], ["c", "b", "a"])
        b = out["devices"][1]
        self.assertEqual((b["complete"], b["incomplete"], b["failure_rate"], b["failed_job_ids"]), (1, 2, 0.667, [2, 5]))
        self.assertEqual((out["jobs_read"], out["truncated"], out["window_hours"]), (7, False, 6.0))
        self.assertEqual([call[2]["offset"] for call in c.calls], [0, 3])
        self.assertEqual(c.calls[0][2]["requested_device_type"], "qemu")
        self.assertEqual(c.calls[0][2]["state"], "Finished")

    def test_reading_stops_at_the_cap(self):
        """With a cap of 2 jobs the answer says it is truncated, and no third page is asked."""
        old = tools.STATS_MAX_JOBS
        tools.STATS_MAX_JOBS = 2
        try:
            c = FakeClient(self.page([(1, "a", "Complete"), (2, "a", "Complete")], True))
            out = json.loads(call_tool(c, "lava_jobs_stats", {})[0])
        finally:
            tools.STATS_MAX_JOBS = old
        self.assertTrue(out["truncated"])
        self.assertEqual(len(c.calls), 1)

    def test_page_error_is_passed_on(self):
        """A failing page ends the call with that error, not a half result."""
        text, is_err = call_tool(FakeClient((403, "no", None)), "lava_jobs_stats", {})
        self.assertTrue(is_err)
        self.assertIn("HTTP 403", text)


class TestSystemInfo(unittest.TestCase):
    """lava_system_info joins host, version and user."""

    def test_combines_three_facts(self):
        """Host from the base URL; version and user from the two system endpoints."""
        c = FakeClient((200, '{"version":"2026.01"}', None), (200, '{"user":"bob"}', None))
        text, is_err = call_tool(c, "lava_system_info", {})
        self.assertFalse(is_err)
        self.assertEqual(json.loads(text), {"instance": "lava.example.org", "version": "2026.01", "user": "bob"})
        self.assertEqual([c_[1] for c_ in c.calls], ["/system/version/", "/system/whoami/"])


class TestPrompts(unittest.TestCase):
    """prompts/list, prompts/get and the initialize additions."""

    CLIENT = FakeClient()

    def test_initialize_announces_prompts_and_instructions(self):
        """Clients learn about prompts from the capabilities and get the usage text."""
        result, _ = handle_rpc(self.CLIENT, {"method": "initialize"})
        self.assertIn("prompts", result["capabilities"])
        self.assertIn("lava_set_device_dictionary", result["instructions"])

    def test_list_and_get(self):
        """Both prompts are listed; devices_status mentions its arguments in the text."""
        result, _ = handle_rpc(self.CLIENT, {"method": "prompts/list"})
        self.assertEqual([p["name"] for p in result["prompts"]], ["devices_status", "device_dictionaries_review"])
        result, err = handle_rpc(self.CLIENT, {"method": "prompts/get", "params": {
            "name": "devices_status", "arguments": {"hours": "6", "device_type": "qemu"}}})
        self.assertIsNone(err)
        text = result["messages"][0]["content"]["text"]
        self.assertIn("last 6 hours", text)
        self.assertIn('device_type="qemu"', text)

    def test_unknown_prompt_is_an_error(self):
        """An unknown name answers with JSON-RPC invalid-params."""
        result, err = handle_rpc(self.CLIENT, {"method": "prompts/get", "params": {"name": "nope"}})
        self.assertIsNone(result)
        self.assertEqual(err["code"], -32602)


if __name__ == "__main__":
    unittest.main()
