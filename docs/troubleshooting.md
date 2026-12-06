# Troubleshooting

## Build issues

**`cargo build` fails with `Permission denied` on a build-script binary.**
You're building on a filesystem that doesn't allow executing files from it
(some FUSE/network mounts). Build on local disk instead — copy the project
there first. This isn't a code bug; `cargo`/`rustc` genuinely need to execute
intermediate binaries during compilation.

## Runtime issues

**`lava-mcp-stdio: LAVA_URL and LAVA_TOKEN must be set in the environment`**
The stdio variant reads these from its own process environment, set by
whatever launched it (your MCP client's config, or your shell). Check the
`env` block in your MCP client config, not your interactive shell's env —
GUI-launched apps often don't inherit your shell's exported variables.

**Rust: `request error: request failed: ... (Connect/Tls/Timeout)`.**
The in-process client could not reach LAVA: DNS failure, TLS handshake
error, or the 60 s timeout. Test the same URL from the same host with
`curl -sS <lava_url>/api/v0.2/jobs/`. Note: the Rust client uses bundled
public CA roots, not the system trust store, so a LAVA behind a private CA
fails the TLS handshake. A `3xx` status is returned as-is (redirects are
not followed): fix `LAVA_URL` to the final `https://` address.

**Server variant: every call returns 401.**
Check, in order: (1) you're sending `Authorization: Bearer <mcp_token>`, not
`Token` (that header scheme is for the *LAVA* side, not the MCP side); (2)
the token in your request matches an `mcp_token` value in `users.json`
exactly (no trailing whitespace/newline — a common `echo` vs `printf`
mistake when writing the file by hand); (3) you restarted the server after
editing `users.json`. Only `rust/server` can reload without a restart
(`POST /admin/reload`, needs `LAVA_MCP_RELOAD_TOKEN`); Python needs a
restart.

**Server variant: `lava_whoami` works but every other tool fails.**
`lava_whoami` never talks to LAVA — it only echoes the mapping. If every
other tool fails, the problem is downstream: check the `lava_url`/
`lava_token` values for that specific `users.json` entry against LAVA
directly (e.g. `curl -H "Authorization: Token <that-token>"
<that-url>/api/v0.2/jobs/`).

## LAVA-side issues (apply regardless of access method)

**`401`/`403` from LAVA itself.**
Bad/expired token, or a permissions issue on the specific object (LAVA has
per-device/per-devicetype submit permissions) — not necessarily a broken
token. Verify the token works for a simple `GET /api/v0.2/jobs/` before
assuming it's an auth bug specifically on the failing call.

**`400` on job submit.**
The definition YAML failed schema or device-compatibility validation. The
response body contains LAVA's own validation error — surface it verbatim
rather than guessing what's wrong; see `lava-skill.md`'s "Error conventions"
section.

**Boot times out / job hangs at boot.**
Almost always a `boot.prompts` mismatch — the string LAVA is waiting for on
the serial console doesn't exactly match what the device under test emits.
See `lava-skill.md`'s "Job definitions" section.

**Job submitted but never scheduled.**
Check device availability first:
`GET /api/v0.2/devices/?device_type=<type>&health=Good&state=Idle` (or the
`lava_list_devices` tool) — if nothing comes back, there's no free/healthy
device of that type right now, which isn't a bug in your job definition.

## Test suite issues

**A test hangs / times out.**
The integration tests bind to `127.0.0.1:0` (ephemeral port) specifically to
avoid port conflicts between runs — if one hangs, check for a stale process
from a previous manual run still holding a fixed port you might have
hardcoded while debugging. None of the committed tests use a fixed port.
