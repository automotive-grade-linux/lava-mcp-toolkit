# Troubleshooting

## Build issues

**`cargo build` fails with `Permission denied` on a build-script binary.**
You're building on a filesystem that doesn't allow executing files from it
(some FUSE/network mounts). Build on local disk instead — copy the project
there first. This isn't a code bug; `cargo`/`rustc` genuinely need to execute
intermediate binaries during compilation.

**C++: `fatal error: nlohmann/json.hpp: No such file or directory`.**
Install the dev package: `apt install nlohmann-json3-dev` (Debian/Ubuntu),
`dnf install json-devel` (Fedora), `brew install nlohmann-json` (macOS).

**Go: `go.sum` missing / module errors.**
There shouldn't be any — the Go implementations have zero third-party
dependencies. If you see module errors, check you're running `go build`
from inside `go/stdio` or `go/server` (each has its own `go.mod`), not from
the repo root.

## Runtime issues

**`lava-mcp-stdio: LAVA_URL and LAVA_TOKEN must be set in the environment`**
The stdio variant reads these from its own process environment, set by
whatever launched it (your MCP client's config, or your shell). Check the
`env` block in your MCP client config, not your interactive shell's env —
GUI-launched apps often don't inherit your shell's exported variables.

**Rust/C++: `request error: failed to spawn curl` / `curl exec failed`.**
`curl` isn't on `PATH` for the process. Confirm with `which curl` in the
same environment the server/process runs in (not just your interactive
shell — a systemd service, for instance, has its own `PATH`).

**Server variant: every call returns 401.**
Check, in order: (1) you're sending `Authorization: Bearer <mcp_token>`, not
`Token` (that header scheme is for the *LAVA* side, not the MCP side); (2)
the token in your request matches an `mcp_token` value in `users.json`
exactly (no trailing whitespace/newline — a common `echo` vs `printf`
mistake when writing the file by hand); (3) you restarted the server after
editing `users.json` — none of the four implementations hot-reload it.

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

**Rust/C++ integration tests fail in CI but pass locally.**
They need a working `curl` binary in the CI image's `PATH`, same as the
runtime requirement above.
