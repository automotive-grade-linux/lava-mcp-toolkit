# Security notes

## Token handling

Three equally-supported places a LAVA token can live, consistent across
every access method in this toolkit:

1. **Environment variable** — `LAVA_TOKEN` (stdio variants, all languages),
   or inside a per-user entry in `users.json` (server variants).
2. **A file** — `scripts/lava-env.sh` reads `$LAVA_TOKEN_FILE` or
   `~/.config/lava/token`; `lavacli` reads `~/.config/lavacli.yaml`.
3. **Never**: hardcoded in a job YAML, a prompt, a commit, or a log line.

Whichever you choose:
- `chmod 600` any file containing a token. `scripts/lava-env.sh` checks this
  and warns (to stderr, never printing the token) if permissions are looser.
- The MCP servers never echo the LAVA token back in a tool result.
  `lava_whoami` (server variant) is deliberately limited to `{mcp_name,
  lava_url}` — no token field exists to leak.
- None of the `server` variants log the LAVA token; the per-call log line is
  `call user=<mcp_name> tool=<tool_name>`, keyed by the *MCP* identity, not
  the LAVA one.

## Threat model for the `server` variant

The server sits between N MCP callers and M LAVA accounts. What it protects
against:
- A caller who only knows their own MCP bearer token cannot obtain another
  caller's LAVA token, nor act as another caller's LAVA identity — lookup is
  by exact token match in `users.json`, with no enumeration endpoint.
- A caller cannot see `users.json` contents through any tool; the mapping is
  server-side only.

What it does **not** protect against (out of scope, needs surrounding infra):
- Network eavesdropping between the MCP caller and the server — put TLS in
  front (see `docs/deployment.md`), since neither `server`
  implementation terminate TLS themselves.
- A compromised `users.json` file on disk — it contains LAVA tokens in
  plaintext by design (this toolkit doesn't implement a secrets-manager
  integration); protect it with filesystem permissions and treat it like any
  other credentials file.
- Anything downstream of a valid LAVA token's actual permissions — LAVA's
  own per-device/per-devicetype submit permissions still apply; this toolkit
  is a transport, not an authorization layer on top of LAVA's.

## Token never in a process argument list (Rust)

The Rust client sends requests in-process (`ureq` + rustls), so the LAVA
token is only a header value in memory. It is never passed to a subprocess,
and therefore cannot be read with `ps` or `/proc/<pid>/cmdline`. Redirects
are not followed (the token cannot be forwarded to another host), and
transport error messages are scrubbed of the token before they are returned.

## Copyright/licensing note on dependencies

- Python: no third-party runtime dependencies at all.
- Rust: `serde_json` and `ureq` (rustls) plus their transitive crates; the
  full, current list is in `rust/*/Cargo.lock` (SBOM regeneration pending,
  see `sbom/README.md`).

Beyond the LAVA calls themselves, none of these introduce network calls or
telemetry.
