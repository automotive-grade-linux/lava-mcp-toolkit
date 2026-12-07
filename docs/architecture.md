# Architecture

## What this toolkit is

A set of independent ways to let an LLM agent (or a human at a terminal)
drive a LAVA instance, without ever putting a LAVA credential in the model's
context:

```
                     ┌─────────────────────┐
  agent / model ───▶ │  MCP tool call        │
                     │  (lava_list_jobs, …)  │
                     └──────────┬────────────┘
                                │
             ┌──────────────────┴──────────────────┐
             │                                       │
   ┌─────────▼─────────┐                 ┌───────────▼───────────┐
   │  <lang>/stdio      │                 │  <lang>/server         │
   │  one process       │                 │  one HTTP listener     │
   │  = one LAVA user    │                 │  N MCP tokens          │
   │  (env vars)         │                 │  → M LAVA users         │
   │                     │                 │  (users.json)           │
   └─────────┬───────────┘                 └───────────┬───────────┘
             │                                          │
             └───────────────────┬──────────────────────┘
                                  │  Authorization: Token <lava-token>
                                  ▼
                     ┌─────────────────────────┐
                     │  LAVA REST API v0.2       │
                     │  /api/v0.2/jobs/ etc.      │
                     └─────────────────────────┘
```

Two independent axes:
- **Language**: Python, Rust — two implementations of the same
  protocol and tool set, so you can pick whatever's easiest to build/deploy
  in your environment. They are not different products; they're ports.
- **Deployment shape**: `stdio` (one process, one LAVA identity, launched
  locally by an MCP client) vs `server` (one long-running HTTP listener,
  many MCP callers each mapped to their own LAVA identity via `users.json`).

Outside the MCP layer entirely, `scripts/` gives you the same LAVA access via
plain `curl` or the third-party `lavacli` tool — see `../lava-skill.md` for
when to reach for which.

## Why an in-process HTTPS client in Rust (`ureq` + rustls)

Python's `urllib` has TLS built in. Rust's standard library does not, so the
Rust `LavaClient` uses the `ureq` crate with rustls (pure-Rust TLS, bundled
CA roots). This replaced an earlier design that shelled out to `curl`: a
subprocess needs the LAVA token in its argument list
(`-H "Authorization: Token ..."`), and any local user could read that with
`ps` or `/proc/<pid>/cmdline` while the request ran. In-process, the token
exists only in this process's memory.

Properties worth knowing:
- Redirects are not followed, so the `Authorization` header can never be
  sent to a different host.
- Every request has a 60 s timeout; response bodies are capped at 32 MiB.
- HTTP 4xx/5xx are returned as results, not errors; only transport failures
  (DNS, TLS, timeout) are errors.
- Trade-off: a larger crate tree than the old `serde_json`-only build (see
  `sbom/README.md`), and no system TLS configuration (a private CA for
  LAVA needs a code change, not a system trust-store entry).

## Why a hand-rolled HTTP server in Rust

Same reasoning in reverse: no web framework dependency, at the cost of a
deliberately minimal HTTP/1.1 implementation (no chunked encoding, no
keep-alive pipelining, one thread per connection). This is adequate for a
JSON-RPC-over-POST MCP transport talking to a handful of concurrent callers;
it is not meant to face the public internet directly — put TLS termination
and a real reverse proxy (nginx/caddy) in front for anything beyond a
trusted LAN or localhost, exactly as the Python server README also
recommends.

## Credential flow in the `server` variant

```
MCP caller  --Authorization: Bearer <mcp_token>-->  server
                                                        │
                                              users.json lookup
                                                        │
                                          {mcp_token, name, lava_url, lava_token}
                                                        │
server --Authorization: Token <lava_token>--> LAVA instance
```

The MCP token and the LAVA token are different values in different
namespaces. The server is the only thing that ever holds both; a caller who
knows their own MCP token cannot recover the LAVA token from any response
(see `lava_whoami`, which deliberately returns only `mcp_name`+`lava_url`;
`mcp_name` is the `name` field of the caller's `users.json` entry).
Several MCP tokens can point at the same LAVA identity (shared quota/account)
or each at a distinct one (per-person accountability) — that's a `users.json`
authoring decision, not a code change.
