# lava-mcp-server (C++)

Multi-tenant MCP server for LAVA, HTTP transport. Depends on **nlohmann-json**
for JSON; the HTTP server itself is a **hand-rolled HTTP/1.1 parser over raw
POSIX sockets** — no web framework — and outbound LAVA API calls shell out to
the system **`curl`** binary (see `../stdio/README.md` for why).

**Requires `curl` on PATH at runtime. Linux/macOS only (POSIX sockets).**

Each caller authenticates with its own MCP bearer token, mapped to a LAVA
user/token via `users.json`. LAVA tokens never reach the caller/model.

## Requirements
- A C++17 compiler with pthreads (`g++`/`clang++`)
- `nlohmann-json` headers (`apt install nlohmann-json3-dev` / `brew install nlohmann-json`)
- `curl` on PATH at runtime

## Layout (TDD-friendly)
- `src/lava_client.{hpp,cpp}`, `src/tools.{hpp,cpp}` — shared with `../stdio`.
- `src/users.{hpp,cpp}` — `UserStore` + pure `parse_user_mappings`.
- `src/http.{hpp,cpp}` — dependency-free HTTP/1.1 parsing (`parse_request`),
  bearer-token extraction, response building — pure functions, tested with
  plain strings, no sockets.
- `src/handler.{hpp,cpp}` — routes a parsed `HttpRequest` to `(status,
  content_type, body)`. Pure/testable: builds `HttpRequest` values directly.
- `src/rpc.{hpp,cpp}` — multi-user JSON-RPC dispatch, including `lava_whoami`.
- `src/main.cpp` — the only file that touches raw sockets directly
  (`serve_one_connection`, one thread per connection, detached).
- `tests/minitest.hpp` — same ~80-line header-only harness as `../stdio`.
- `tests/test_main.cpp` — 16 tests: mapping validation, HTTP parsing, pure
  handler routing, and one full integration test that binds a real ephemeral
  TCP port and drives the exact `handle()` path over a live socket.

## Build & test
```
make
make test
```

## Setup
1. Copy `users.example.json` → `users.json`, fill in real tokens, `chmod 600`.
2. Run:
   ```
   LAVA_MCP_USERS_FILE=/path/to/users.json LAVA_MCP_ADDR=127.0.0.1:8787 ./lava-mcp-server
   ```
3. `POST /mcp` with `Authorization: Bearer <mcp_token>`. `GET /healthz` for
   liveness. Put TLS termination (nginx/caddy) in front if reachable outside
   localhost — this server speaks plain HTTP only, one request per connection
   (no keep-alive, no chunked transfer-encoding).

## Tools exposed
`lava_whoami` + all tools from `../stdio`.

## Notes / what's intentionally not done
- One detached thread per connection, no connection pooling.
- No hot-reload of `users.json` at runtime (`reload()` exists on `UserStore`
  for future use, e.g. behind a signal handler, but nothing calls it yet).
- Minimal HTTP/1.1 parsing: no chunked bodies, no pipelining.

Companion docs: `../../lava-skill.md`, `../../docs/`.
