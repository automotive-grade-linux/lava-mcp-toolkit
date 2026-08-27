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
  front (see `docs/deployment.md`), since none of the four `server`
  implementations terminate TLS themselves.
- A compromised `users.json` file on disk — it contains LAVA tokens in
  plaintext by design (this toolkit doesn't implement a secrets-manager
  integration); protect it with filesystem permissions and treat it like any
  other credentials file.
- Anything downstream of a valid LAVA token's actual permissions — LAVA's
  own per-device/per-devicetype submit permissions still apply; this toolkit
  is a transport, not an authorization layer on top of LAVA's.

## curl-subprocess argument safety (Rust, C++)

Both languages build the `curl` invocation as an **argv array** passed
directly to `execvp`/`std::process::Command`, never as an interpolated shell
string. A job ID, hostname, or query parameter containing shell metacharacters
(`; | & $(...)` etc.) is passed to curl as a literal argument, not
interpreted by a shell — there is no shell in the child process at all. This
is the same reasoning as "always use parameterized SQL queries," applied to
subprocess invocation.

## Copyright/licensing note on dependencies

- Go/Python: no third-party runtime dependencies at all.
- Rust: `serde`/`serde_json` (MIT/Apache-2.0), build-time only.
- C++: `nlohmann-json` (MIT), a build-time header dependency you install via
  your platform's package manager (not vendored into this repo).

None of these introduce network calls, telemetry, or anything beyond JSON
parsing/serialization.
