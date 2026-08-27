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
- **Language**: Go, Python, Rust, C++ — four implementations of the same
  protocol and tool set, so you can pick whatever's easiest to build/deploy
  in your environment. They are not different products; they're ports.
- **Deployment shape**: `stdio` (one process, one LAVA identity, launched
  locally by an MCP client) vs `server` (one long-running HTTP listener,
  many MCP callers each mapped to their own LAVA identity via `users.json`).

Outside the MCP layer entirely, `scripts/` gives you the same LAVA access via
plain `curl` or the third-party `lavacli` tool — see `../lava-skill.md` for
when to reach for which.

## Why curl-subprocess in Rust/C++

Go's `net/http` and Python's `urllib` both ship with TLS support built in.
Rust and C++ don't have that in their standard libraries — you'd normally
reach for a crate/library (`reqwest`+`native-tls`, `libcurl`, OpenSSL
bindings, ...). Those pull in a lot of transitive dependencies and, on older
toolchains, can fail to build at all (see `rust/stdio/README.md` for a
concrete example we hit).

Instead, the Rust and C++ `LavaClient` implementations shell out to the
system **`curl`** binary via `argv`-array subprocess calls (never a shell
string — no injection risk from job IDs, hostnames, etc. ending up in a
command line). This is not a hack: it's the same "direct curl" access method
documented as a first-class option in `lava-skill.md`, just automated. The
trade-off is an explicit runtime dependency on `curl` being on `PATH`,
documented in each of those READMEs.

## Why hand-rolled HTTP servers in Rust/C++

Same reasoning in reverse: no web framework dependency, at the cost of a
deliberately minimal HTTP/1.1 implementation (no chunked encoding, no
keep-alive pipelining, one thread per connection). This is adequate for a
JSON-RPC-over-POST MCP transport talking to a handful of concurrent callers;
it is not meant to face the public internet directly — put TLS termination
and a real reverse proxy (nginx/caddy) in front for anything beyond a
trusted LAN or localhost, exactly as the Go/Python server READMEs also
recommend.

## Credential flow in the `server` variant

```
MCP caller  --Authorization: Bearer <mcp_token>-->  server
                                                        │
                                              users.json lookup
                                                        │
                                          {name, lava_url, lava_token}
                                                        │
server --Authorization: Token <lava_token>--> LAVA instance
```

The MCP token and the LAVA token are different values in different
namespaces. The server is the only thing that ever holds both; a caller who
knows their own MCP token cannot recover the LAVA token from any response
(see `lava_whoami`, which deliberately returns only `name`+`lava_url`).
Several MCP tokens can point at the same LAVA identity (shared quota/account)
or each at a distinct one (per-person accountability) — that's a `users.json`
authoring decision, not a code change.
