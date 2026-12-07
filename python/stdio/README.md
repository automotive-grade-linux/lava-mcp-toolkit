# lava-mcp-stdio (Python)

Single-identity MCP server for LAVA, stdio transport. Pure standard library
(`json`, `urllib`) — no `pip install`, Python 3.10+. Functionally identical to
`../../.ATTIC/go/stdio`.

## Layout (TDD-friendly)
- `lava_client.py` — `LavaClient` + pure helpers `build_url`/`format_result`.
  The network call goes through a single `_urlopen` seam so tests can
  `unittest.mock.patch.object` it instead of touching real sockets.
- `tools.py` — tool schemas + `call_tool` dispatch.
- `rpc.py` — JSON-RPC/MCP method dispatch (`handle_rpc`).
- `main.py` — thin stdin/stdout loop only.
- `test_lava_mcp.py` — 17 unit tests, all mocked, no real network.

## Test
```
python3 -m unittest discover -v
```

## Run / register
```
LAVA_URL=https://lava.automotivelinux.org LAVA_TOKEN=<token> python3 main.py
```
```json
{
  "mcpServers": {
    "lava": {
      "command": "python3",
      "args": ["/path/to/lava-mcp-stdio-py/main.py"],
      "env": { "LAVA_URL": "https://lava.automotivelinux.org", "LAVA_TOKEN": "your-token" }
    }
  }
}
```

## Example invocation

Once `LAVA_URL`/`LAVA_TOKEN` are set, the process speaks line-delimited
JSON-RPC on stdin/stdout — this is what an MCP client does under the hood.
To try it by hand:

```
printf '{"jsonrpc":"2.0","id":1,"method":"initialize","params":{}}\n{"jsonrpc":"2.0","method":"notifications/initialized"}\n{"jsonrpc":"2.0","id":2,"method":"tools/call","params":{"name":"lava_list_jobs","arguments":{"health":"Incomplete","limit":"5"}}}\n' \
  | LAVA_URL=https://lava.automotivelinux.org LAVA_TOKEN=<your-token> python3 main.py
```

Response (one JSON object per line; wrapped here for readability):
```json
{"jsonrpc": "2.0", "id": 1, "result": {"protocolVersion": "2024-11-05", "capabilities": {"tools": {}}, "serverInfo": {"name": "lava-mcp-stdio", "version": "0.1.0"}}}
{"jsonrpc": "2.0", "id": 2, "result": {"content": [{"type": "text", "text": "HTTP 200\n{\"count\": 2, \"results\": [{\"id\": 145321, \"description\": \"agl-healthcheck\", \"state\": \"Finished\", \"health\": \"Incomplete\", \"device_type\": \"qemux86-64\"}, {\"id\": 145298, \"description\": \"agl-healthcheck\", \"state\": \"Finished\", \"health\": \"Incomplete\", \"device_type\": \"qemux86-64\"}]}"}], "isError": false}}
```
(Job IDs/values above are illustrative — captured against a local mock LAVA
backend while writing this doc, not a live query. Real output shape is
identical.)

## Tools exposed
32 tools (the `server` variant adds `lava_whoami`, 33). Tools that change the
LAVA instance are marked with a star; every tool carries MCP annotations
(`readOnlyHint` / `destructiveHint`) so a client can ask before running one.

| Area | Tools |
|---|---|
| Jobs | `lava_list_jobs`, `lava_get_job`, `lava_job_definition`, `lava_job_logs`, `lava_job_suites`, `lava_job_results`, `lava_job_metadata`, `lava_jobs_queue`, `lava_jobs_stats`, `lava_validate_job`, `lava_submit_job` ★, `lava_resubmit_job` ★, `lava_cancel_job` ★ |
| Device types | `lava_list_device_types`, `lava_get_device_type`, `lava_device_type_template`, `lava_device_type_health_check`, `lava_set_device_type_template` ★, `lava_set_device_type_health_check` ★ |
| Devices | `lava_list_devices`, `lava_get_device`, `lava_device_dictionary`, `lava_set_device_dictionary` ★, `lava_set_device_health` ★ |
| Workers | `lava_list_workers`, `lava_get_worker`, `lava_worker_config`, `lava_set_worker_health` ★ |
| Other | `lava_list_tags`, `lava_get_tag`, `lava_system_info`, `lava_raw_request` ★ (any REST call) |

`lava_list_jobs` filters server-side by state, health, device type, device,
submitter and `since_hours`. `lava_jobs_stats` counts the finished jobs of
every device over a time window (default 24 h, at most 1000 jobs) and ranks
the devices by failure rate, with some failed job ids each.

The servers also offer two MCP prompts, `devices_status` and
`device_dictionaries_review`, and send usage `instructions` at initialize.
Setting a template or dictionary needs the matching LAVA permission; the
tools return LAVA's refusal as an error result.

Companion docs: `../../lava-skill.md`, `../../docs/`.
