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
`lava_list_jobs`, `lava_get_job`, `lava_job_logs`, `lava_submit_job`, `lava_cancel_job`,
`lava_list_devices`, `lava_get_device`, `lava_raw_request`.

Companion docs: `../../lava-skill.md`, `../../docs/`.
