# lava-mcp-server (Go)

Multi-tenant MCP server for LAVA, HTTP transport, stdlib only (no deps, no
go.sum). Each caller authenticates with its own MCP bearer token, mapped to a
LAVA user/token via `users.json`. LAVA tokens never reach the caller/model.

## Layout (TDD-friendly)
- `lava.go`, `tools.go` — shared LAVA client + tool dispatch (same code as
  `../stdio`, single-LAVA-client-per-call).
- `users.go` — `UserStore`: loads/validates the MCP-token → LAVA-identity
  mapping file. `ParseUserMappings` is a pure function (no file I/O) for easy
  testing of validation rules.
- `rpc.go` — multi-user JSON-RPC dispatch (`HandleRPC`, `CallToolAsUser`),
  including the `lava_whoami` identity-check tool.
- `main.go` — thin HTTP wiring (`BearerToken` extraction is factored out and
  tested separately; `mcpHandler` is tested via `httptest.NewRecorder`, no
  real listening socket needed).
- `rpc_test.go`, `lava_test.go` — unit tests.

## Build & test
```
go build -o lava-mcp-server .
go test ./... -v
```

## Setup
1. Copy `users.example.json` → `users.json`, fill in real tokens, `chmod 600`.
   Multiple entries can share the same `lava_url`/`lava_token` (N MCP users →
   1 LAVA user); different entries can point at different LAVA users.
2. Run:
   ```
   LAVA_MCP_USERS_FILE=/path/to/users.json LAVA_MCP_ADDR=127.0.0.1:8787 ./lava-mcp-server
   ```
3. `POST /mcp` with `Authorization: Bearer <mcp_token>` per call. `GET /healthz`
   for liveness. Put TLS termination (nginx/caddy) in front if reachable
   outside localhost.

## Tools exposed
`lava_whoami` + all tools from `../stdio`.

Companion docs: `../../lava-skill.md`, `../../docs/`.
