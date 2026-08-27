# Deployment

## Choosing a variant

| Situation | Use |
|---|---|
| One person, one LAVA account, running Claude Desktop/Code locally | `<lang>/stdio` |
| One CI job, one service account | `<lang>/stdio`, env vars set by the CI runner |
| A team, several people/agents, one or more LAVA accounts, want central control of who's mapped to what | `<lang>/server` |
| No MCP client available, just a terminal or a CI script | `scripts/` (curl) or `lavacli` |

## Choosing a language

All four are functionally identical (same tool names, same JSON-RPC surface,
same test coverage philosophy). Pick based on your environment:

| Language | Pick it when |
|---|---|
| **Go** | You want a single static-ish binary and don't already have Python/Rust/C++ tooling. Simplest build (`go build`), no runtime dependency beyond the binary itself. |
| **Python** | You want to read/patch the code without a compile step, or you're deploying somewhere Python is already guaranteed (most CI images). No compile step, but the interpreter + stdlib must be present at runtime. |
| **Rust** | You want a single compiled binary and are comfortable with `cargo`. Requires `curl` on PATH at runtime (see architecture.md). |
| **C++** | You need to integrate into an existing C++ build system, or want the smallest possible runtime footprint. Requires `nlohmann-json` at build time and `curl` on PATH at runtime. Linux/macOS only (POSIX sockets) for the `server` variant. |

## stdio: local registration

Every `stdio` variant is registered with an MCP client the same way —
command + environment variables. Example (Claude Desktop/Code-style config,
adjust `command`/`args` per language):

```json
{
  "mcpServers": {
    "lava": {
      "command": "/path/to/lava-mcp-stdio",
      "env": {
        "LAVA_URL": "https://lava.automotivelinux.org",
        "LAVA_TOKEN": "your-token-here"
      }
    }
  }
}
```
For Python: `"command": "python3", "args": ["/path/to/main.py"]`.
Need a second identity? Run a second process with a different `env` block
and a different key under `mcpServers`.

## server: production checklist

1. **Build** the binary/script for your chosen language (see that
   language's `server/README.md`).
2. **Create `users.json`** from `users.example.json`. One entry per MCP
   caller; multiple entries may share the same `lava_url`/`lava_token`.
   `chmod 600 users.json`.
3. **Run it** bound to `127.0.0.1` by default. Don't bind `0.0.0.0` directly
   to the internet — see step 4.
4. **Put TLS + a real HTTP server in front** (nginx/caddy/Traefik) if this
   needs to be reachable from outside localhost/a trusted LAN. None of the
   four `server` implementations terminate TLS themselves.
5. **Process supervision**: run under systemd/supervisord/your container
   orchestrator like any other long-running service. None of the four
   implementations daemonize themselves or write a pidfile.
6. **Logging**: all four log one line per tool call to stderr
   (`call user=<name> tool=<tool> ...`). Redirect/collect that as you would
   any other service's stderr.
7. **Restart to rotate `users.json`** — none of the four support hot-reload
   yet (the Rust and Go `UserStore` types both expose a `reload()` you could
   wire to a signal handler if you need this later).

### Example systemd unit (Go, adjust binary path per language)
```ini
[Unit]
Description=lava-mcp-server
After=network.target

[Service]
ExecStart=/opt/lava-mcp/lava-mcp-server
Environment=LAVA_MCP_USERS_FILE=/etc/lava-mcp/users.json
Environment=LAVA_MCP_ADDR=127.0.0.1:8787
Restart=on-failure
User=lava-mcp
NoNewPrivileges=true
ProtectSystem=strict
ReadOnlyPaths=/etc/lava-mcp

[Install]
WantedBy=multi-user.target
```

### Example nginx TLS front-end
```nginx
server {
    listen 443 ssl;
    server_name lava-mcp.example.org;
    ssl_certificate     /etc/letsencrypt/live/lava-mcp.example.org/fullchain.pem;
    ssl_certificate_key /etc/letsencrypt/live/lava-mcp.example.org/privkey.pem;

    location / {
        proxy_pass http://127.0.0.1:8787;
        proxy_set_header Authorization $http_authorization;
    }
}
```

## Runtime dependencies summary

| Variant | Runtime deps |
|---|---|
| go/stdio, go/server | none beyond the compiled binary |
| python/stdio, python/server | Python 3.10+ interpreter |
| rust/stdio, rust/server | `curl` on PATH |
| cpp/stdio | `curl` on PATH |
| cpp/server | `curl` on PATH, POSIX sockets (Linux/macOS) |
