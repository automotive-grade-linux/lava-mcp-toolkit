# lava-mcp-stdio (Rust)

Single-identity MCP server for LAVA, stdio transport. Dependencies:
`serde_json` and `ureq` (with rustls for TLS), fetched from crates.io at
build time. Outbound LAVA API calls run **in-process**: the LAVA token is a
header value in memory only and never appears in a process argument list, so
it cannot be read with `ps` or `/proc/<pid>/cmdline`. No `curl` and no
system TLS library are needed at runtime. Redirects are not followed (the
token must never be sent to another host) and every call has a 60 s timeout.

One process = one LAVA user; the OS process boundary is the auth boundary.
For several independent callers, see `../server` instead.

## Layout (TDD-friendly)
- `src/lava_client.rs` — `LavaClient`. `build_url` and `format_result` are
  pure functions tested without network; the `do_request_*` tests start a
  real one-shot TCP listener on loopback and drive `LavaClient::do_request`
  through the real `ureq` client (auth header, JSON body, 404, redirect,
  connection refused).
- `src/tools.rs` — tool schemas + `call_tool` dispatch.
- `src/rpc.rs` — JSON-RPC/MCP method dispatch (`handle_rpc`).
- `src/main.rs` — thin stdin/stdout wiring only.

## Build & test
```
cargo build --release
cargo test
```
> Note: if you copy this project onto a filesystem that doesn't support
> executing files (e.g. some network/FUSE mounts), `cargo build` will fail
> with a `Permission denied` on a build-script binary. Build on local disk.

## Run / register
```
LAVA_URL=https://lava.automotivelinux.org LAVA_TOKEN=<token> ./target/release/lava-mcp-stdio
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

Once built and with `LAVA_URL`/`LAVA_TOKEN` set, the
binary speaks line-delimited JSON-RPC on stdin/stdout — this is what an MCP
client does under the hood. To try it by hand:

```
printf '{"jsonrpc":"2.0","id":1,"method":"initialize","params":{}}\n{"jsonrpc":"2.0","method":"notifications/initialized"}\n{"jsonrpc":"2.0","id":2,"method":"tools/call","params":{"name":"lava_list_jobs","arguments":{"health":"Incomplete","limit":"5"}}}\n' \
  | LAVA_URL=https://lava.automotivelinux.org LAVA_TOKEN=<your-token> ./target/release/lava-mcp-stdio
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
