# lava-mcp-server (Python)

Multi-tenant MCP server for LAVA, HTTP transport (`http.server.ThreadingHTTPServer`).
Pure standard library — no `pip install`, Python 3.10+. Functionally identical
to `../../.ATTIC/go/server`.

## Layout (TDD-friendly)
- `lava_client.py`, `tools.py` — shared with `../stdio`.
- `users.py` — `UserStore` + pure `parse_user_mappings` (validation logic
  tested with no file I/O).
- `rpc.py` — multi-user dispatch (`handle_rpc`, `call_tool_as_user`),
  including `lava_whoami`.
- `main.py` — `bearer_token()` extracted as a pure function; `Handler` is a
  thin `BaseHTTPRequestHandler`.
- `test_lava_mcp_server.py` — mix of pure unit tests (mapping validation,
  bearer parsing, whoami-never-leaks-token) and one real integration test
  that starts `ThreadingHTTPServer` on an ephemeral port and drives it with
  actual HTTP requests over loopback.

## Test
```
python3 -m unittest discover -v
```

## Setup
1. Copy `users.example.json` → `users.json`, fill in real tokens, `chmod 600`.
   Multiple entries can share the same `lava_url`/`lava_token` (N MCP users →
   1 LAVA user); different entries can point at different LAVA users.
2. Run:
   ```
   LAVA_MCP_USERS_FILE=/path/to/users.json LAVA_MCP_ADDR=127.0.0.1:8787 python3 main.py
   ```
3. `POST /mcp` with `Authorization: Bearer <mcp_token>` per call. `GET /healthz`
   for liveness. Put TLS termination (nginx/caddy) in front if reachable
   outside localhost — this server speaks plain HTTP only.

## Tools exposed
`lava_whoami` + all tools from `../stdio`.

## Notes
`ThreadingHTTPServer` is fine for a handful of concurrent AGL users; for
heavier load put a real WSGI server behind a reverse proxy instead.

Companion docs: `../../lava-skill.md`, `../../docs/`.
