# lava-mcp-server (Rust)

Multi-tenant MCP server for LAVA, HTTP transport. Dependencies: `serde_json`
and `ureq` (rustls). The HTTP server itself is a **hand-rolled HTTP/1.1
parser over `std::net::TcpListener`** — no web framework — and outbound LAVA
API calls run in-process via `ureq` (see `../stdio/README.md`): LAVA tokens
never appear in a process argument list, and no `curl` is needed at runtime.

Each caller authenticates with its own MCP bearer token, mapped to a LAVA
user/token via `users.json`. LAVA tokens never reach the caller/model.

## Layout (TDD-friendly)
- `src/lava_client.rs`, `src/tools.rs` — shared with `../stdio`.
- `src/users.rs` — `UserStore` + pure `parse_user_mappings`.
- `src/http.rs` — dependency-free HTTP/1.1 request parsing (`parse_request`),
  bearer-token extraction, and response building — all pure functions, unit
  tested with plain strings, no sockets.
- `src/handler.rs` — routes a parsed `HttpRequest` to `(status, content_type,
  body)`. Also pure/testable: constructs `HttpRequest` values directly rather
  than going through a socket.
- `src/rpc.rs` — multi-user JSON-RPC dispatch, including `lava_whoami`.
- `src/main.rs` — the only file that touches `TcpListener`/`TcpStream`
  directly (`serve_one_connection`); includes one full integration test that
  binds a real ephemeral port and drives the exact code path `main` uses.

## Build & test
```
cargo build --release
cargo test
```
> Note: if you copy this project onto a filesystem that doesn't support
> executing files (e.g. some network/FUSE mounts), `cargo build` will fail
> with a `Permission denied` on a build-script binary. Build on local disk.

## Setup
1. Copy `users.example.json` → `users.json`, fill in real tokens, `chmod 600`.
2. Run:
   ```
   LAVA_MCP_USERS_FILE=/path/to/users.json LAVA_MCP_ADDR=127.0.0.1:8787 ./target/release/lava-mcp-server
   ```
3. `POST /mcp` with `Authorization: Bearer <mcp_token>`. `GET /healthz` for
   liveness. Put TLS termination (nginx/caddy) in front if reachable outside
   localhost — this server speaks plain HTTP only, and does not support
   keep-alive pipelining (each connection serves exactly one request).

## Hot reload (no restart)

Set `LAVA_MCP_RELOAD_TOKEN` to enable `POST /admin/reload`. Without it, that
route responds `404` — as if it didn't exist — so an unauthenticated caller
can't even tell the admin surface is present. This is off by default.

```
LAVA_MCP_USERS_FILE=/path/to/users.json LAVA_MCP_RELOAD_TOKEN=<reload-secret> ./target/release/lava-mcp-server
```

To add/remove a user without restarting the process: edit `users.json`, then
```
curl -X POST -H "Authorization: Bearer <reload-secret>" http://127.0.0.1:8787/admin/reload
# {"reloaded":true,"user_count":4}
```
If the edited file is malformed (missing field, invalid JSON), the reload
fails with `500` and the **previous mapping stays active** — a bad edit
degrades to "reload had no effect," never a crash or a dropped user base.
Validation happens before the in-memory map is swapped (see
`UserStore::reload` in `src/users.rs`), and `handler::handle`'s
`admin_reload_bad_edit_keeps_previous_mapping_and_does_not_crash` test
asserts exactly this.

See `../../docker-compose.yml` for a container setup wired to this endpoint.

## Tools exposed
`lava_whoami` + all tools from `../stdio`.

## Notes / what's intentionally not done
- One thread per connection, no connection pooling/keep-alive, no chunked
  transfer-encoding support.
- Limits: request bodies above 10 MiB get `413` (not read); a client that
  stalls for 30 s on a socket read is dropped; outbound LAVA calls time out
  after 60 s, do not follow redirects, and read at most 32 MiB of response.

Companion docs: `../../lava-skill.md`, `../../docs/`.
