# lava-mcp-stdio (Go)

Single-identity MCP server for LAVA, stdio transport, stdlib only (no deps, no
go.sum). One process = one LAVA user; the OS process boundary is the auth
boundary. For several independent callers, see `../server` instead.

## Layout (TDD-friendly)
- `lava.go` — `LavaClient`: URL building + HTTP call + result formatting. Pure
  functions where possible (`BuildURL`, `FormatResult`) so they're testable
  without a network.
- `tools.go` — tool schemas and `CallTool` dispatch.
- `rpc.go` — JSON-RPC/MCP method dispatch (`HandleRPC`).
- `main.go` — thin stdin/stdout wiring only; no logic lives here.
- `lava_test.go` — unit tests, using `net/http/httptest` to stand in for LAVA
  (no real network calls in the test suite).

## Build & test
```
go build -o lava-mcp-stdio .
go test ./... -v
```

## Run / register
```
LAVA_URL=https://lava.automotivelinux.org LAVA_TOKEN=<token> ./lava-mcp-stdio
```
```json
{
  "mcpServers": {
    "lava": {
      "command": "/path/to/lava-mcp-stdio",
      "env": { "LAVA_URL": "https://lava.automotivelinux.org", "LAVA_TOKEN": "your-token" }
    }
  }
}
```

## Example invocation

Once built and with `LAVA_URL`/`LAVA_TOKEN` set, the binary speaks
line-delimited JSON-RPC on stdin/stdout — this is what an MCP client does
under the hood. To try it by hand:

```
printf '{"jsonrpc":"2.0","id":1,"method":"initialize","params":{}}\n{"jsonrpc":"2.0","method":"notifications/initialized"}\n{"jsonrpc":"2.0","id":2,"method":"tools/call","params":{"name":"lava_list_jobs","arguments":{"health":"Incomplete","limit":"5"}}}\n' \
  | LAVA_URL=https://lava.automotivelinux.org LAVA_TOKEN=<your-token> ./lava-mcp-stdio
```

Response (one JSON object per line; wrapped here for readability):
```json
{"jsonrpc":"2.0","id":1,"result":{"protocolVersion":"2024-11-05","capabilities":{"tools":{}},"serverInfo":{"name":"lava-mcp-stdio","version":"0.1.0"}}}
{"jsonrpc":"2.0","id":2,"result":{"isError":false,"content":[{"type":"text","text":"HTTP 200\n{\"count\": 2, \"results\": [{\"id\": 145321, \"description\": \"agl-healthcheck\", \"state\": \"Finished\", \"health\": \"Incomplete\", \"device_type\": \"qemux86-64\"}, {\"id\": 145298, \"description\": \"agl-healthcheck\", \"state\": \"Finished\", \"health\": \"Incomplete\", \"device_type\": \"qemux86-64\"}]}"}]}}
```
(Job IDs/values above are illustrative — captured against a local mock LAVA
backend while writing this doc, not a live query. Real output shape is
identical.)

## Tools exposed
`lava_list_jobs`, `lava_get_job`, `lava_job_logs`, `lava_submit_job`, `lava_cancel_job`,
`lava_list_devices`, `lava_get_device`, `lava_raw_request`.

Companion docs: `../../lava-skill.md`, `../../docs/`.
