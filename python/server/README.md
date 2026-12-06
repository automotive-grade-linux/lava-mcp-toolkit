# lava-mcp-server (Python)

Multi-tenant MCP server for LAVA, HTTP transport (`http.server.ThreadingHTTPServer`).
Pure standard library — no `pip install`, Python 3.10+. Functionally identical
to `../../rust/server` (same routes, status codes, limits and tools).

## Layout (TDD-friendly)
- `lava_client.py`, `tools.py` — shared with `../stdio`.
- `users.py` — `UserStore` + pure `parse_user_mappings` (validation logic
  tested with no file I/O).
- `rpc.py` — multi-user dispatch (`handle_rpc`, `call_tool_as_user`),
  including `lava_whoami`.
- `main.py` — `bearer_token()` extracted as a pure function; `Handler` is a
  thin `BaseHTTPRequestHandler` (routing, auth, input limits, `/admin/reload`).
- `test_lava_mcp_server.py` — mix of pure unit tests (mapping validation,
  bearer parsing, whoami-never-leaks-token) and real integration tests
  that start `ThreadingHTTPServer` on an ephemeral port and drive it with
  actual HTTP requests over loopback (routing, 400/405/413, `/admin/reload`).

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

## Hot reload (no restart)

Set `LAVA_MCP_RELOAD_TOKEN` to enable `POST /admin/reload`. Without it the
route answers `404`, as if it did not exist. After editing `users.json`:
```
curl -X POST -H "Authorization: Bearer <reload-secret>" http://127.0.0.1:8787/admin/reload
# {"reloaded":true,"user_count":4}
```
A malformed file gives `500` and the previous mapping stays active.

## Limits
Request bodies above 10 MiB get `413` (not read); a client that stalls for
30 s on a socket read is dropped; outbound LAVA calls time out after 60 s,
do not follow redirects, and read at most 32 MiB of response.

## Tools exposed
`lava_whoami` + all tools from `../stdio`.

## Notes
`ThreadingHTTPServer` is fine for a handful of concurrent AGL users; for
heavier load put a real WSGI server behind a reverse proxy instead.

Companion docs: `../../lava-skill.md`, `../../docs/`.
