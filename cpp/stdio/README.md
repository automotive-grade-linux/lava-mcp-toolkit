# lava-mcp-stdio (C++)

Single-identity MCP server for LAVA, stdio transport. Depends on
**nlohmann-json** for JSON and shells out to the system **`curl`** binary for
outbound LAVA API calls (same rationale as the Rust port: keeps this out of
the TLS-library business, and mirrors the "direct curl" access method
documented in `../../lava-skill.md`).

**Requires `curl` on PATH at runtime.**

One process = one LAVA user; the OS process boundary is the auth boundary.
For several independent callers, see `../server` instead.

## Requirements
- A C++17 compiler (`g++`/`clang++`)
- `nlohmann-json` headers:
  - Debian/Ubuntu: `apt install g++ nlohmann-json3-dev`
  - Fedora: `dnf install gcc-c++ json-devel`
  - macOS: `brew install nlohmann-json`
- `curl` on PATH at runtime

## Layout (TDD-friendly)
- `src/lava_client.{hpp,cpp}` — `LavaClient`; `build_url`, `build_curl_args`,
  `parse_curl_output` are free functions tested without invoking curl. Actual
  process spawning goes through fork+execvp (`run_argv_capture_stdout`) —
  argv array, no shell interpolation, so there's no injection risk from
  values like job IDs or hostnames ending up in a curl command line.
- `src/tools.{hpp,cpp}` — tool schemas + `call_tool` dispatch.
- `src/rpc.{hpp,cpp}` — JSON-RPC/MCP method dispatch (`handle_rpc`).
- `src/main.cpp` — thin stdin/stdout wiring only.
- `tests/minitest.hpp` — ~80-line header-only test harness (no external test
  framework dependency): `TEST(name) { ... }` + `ASSERT_*` macros, self-
  registering, run via a generated `main()`.
- `tests/test_main.cpp` — 20 tests, including one that opens a real TCP
  socket on loopback and drives `LavaClient::do_request` through the actual
  `curl` binary end to end.

## Build & test
```
make
make test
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

Once built and with `LAVA_URL`/`LAVA_TOKEN` set (and `curl` on PATH), the
binary speaks line-delimited JSON-RPC on stdin/stdout — this is what an MCP
client does under the hood. To try it by hand:

```
printf '{"jsonrpc":"2.0","id":1,"method":"initialize","params":{}}\n{"jsonrpc":"2.0","method":"notifications/initialized"}\n{"jsonrpc":"2.0","id":2,"method":"tools/call","params":{"name":"lava_list_jobs","arguments":{"health":"Incomplete","limit":"5"}}}\n' \
  | LAVA_URL=https://lava.automotivelinux.org LAVA_TOKEN=<your-token> ./lava-mcp-stdio
```

Response (one JSON object per line; wrapped here for readability):
```json
{"id":1,"jsonrpc":"2.0","result":{"capabilities":{"tools":{}},"protocolVersion":"2024-11-05","serverInfo":{"name":"lava-mcp-stdio","version":"0.1.0"}}}
{"id":2,"jsonrpc":"2.0","result":{"content":[{"text":"HTTP 200\n{\"count\": 2, \"results\": [{\"id\": 145321, \"description\": \"agl-healthcheck\", \"state\": \"Finished\", \"health\": \"Incomplete\", \"device_type\": \"qemux86-64\"}, {\"id\": 145298, \"description\": \"agl-healthcheck\", \"state\": \"Finished\", \"health\": \"Incomplete\", \"device_type\": \"qemux86-64\"}]}","type":"text"}],"isError":false}}
```
(Job IDs/values above are illustrative — captured against a local mock LAVA
backend while writing this doc, not a live query. Real output shape is
identical.)

## Tools exposed
`lava_list_jobs`, `lava_get_job`, `lava_job_logs`, `lava_submit_job`, `lava_cancel_job`,
`lava_list_devices`, `lava_get_device`, `lava_raw_request`.

Companion docs: `../../lava-skill.md`, `../../docs/`.
