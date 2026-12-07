# Security Policy

## Reporting a vulnerability

If you find a security issue in any part of this toolkit (either of the two
MCP server implementations, the Docker/Caddy setup, or the helper scripts),
please report it privately rather than opening a public issue, so there's
time to fix it before it's public knowledge:

- Preferred: open a private security advisory on the repository (GitHub:
  Security → Advisories → "Report a vulnerability") if this repo is hosted
  somewhere that supports that.
- Otherwise: contact the maintainer listed in the repository's metadata
  directly, with enough detail to reproduce the issue.

Please include: which language/variant is affected (e.g. "rust/server"),
the affected file(s)/endpoint, a reproduction, and the impact you believe it
has (e.g. "leaks a LAVA token to an unauthenticated caller" vs. "denial of
service via oversized request").

## What counts as in scope

- Anything that lets an unauthenticated or under-authenticated caller reach
  a LAVA token, another MCP user's identity, or the `/admin/reload` endpoint
  it shouldn't have access to.
- Anything that lets request data (job IDs, hostnames, query strings, job
  definition YAML) escape its intended parameter and get interpreted as a
  shell command, HTTP header injection, or similar — see
  `docs/security.md`'s note on argv-array subprocess calls for what's
  already mitigated by design.
- Denial-of-service issues specific to this code (e.g. unbounded memory
  growth reading a request) rather than generic "any server can be DoS'd
  with enough traffic."
- Supply-chain concerns in the pinned dependencies (`sbom/`).

## What's out of scope

- Vulnerabilities in LAVA itself, `lavacli`, `caddy`, or base Docker
  images — report those upstream, though a note here linking to the
  upstream report is still welcome so other users of this toolkit know.
- Issues that require an attacker to already have a valid MCP token or
  LAVA token for the specific identity being attacked (that's the trust
  boundary this toolkit assumes — see `docs/security.md`'s threat model).
- Missing hardening that's already documented as a known limitation (e.g.
  "the Rust HTTP server doesn't support keep-alive" is a known,
  documented design trade-off, not a vulnerability).

## Supported versions

This toolkit doesn't yet have multiple maintained release branches — see
`CHANGELOG.md` for the version history. Fixes land on the latest version;
there's no backport policy yet because there's only been one release. If
that changes, this section will be updated to say which versions still get
security fixes.

## Response expectations

This is a community-maintained toolkit, not a vendor with a contractual SLA.
Best-effort target: acknowledgment within a few days, a fix or mitigation
guidance within a couple of weeks for anything credible, faster for anything
that leaks credentials. If you need a firmer commitment than "best effort,"
that's a conversation to have with whoever is operating your deployment of
this toolkit, not with the upstream project.

## Known-safe-by-design choices worth knowing about (not vulnerabilities)

These are intentional and documented, listed here so a report isn't needed
for them:
- `/admin/reload` (both servers) is disabled unless `LAVA_MCP_RELOAD_TOKEN` is
  explicitly set, and returns `404` (not `401`) when disabled.
- `lava_whoami` never returns a LAVA token, by construction, in both
  language implementations.
- Rust sends LAVA requests in-process (`ureq` + rustls): the LAVA token is never
  in a process argument list, so `ps` cannot show it.
- Neither `server` implementation terminate TLS themselves —
  that's intentionally left to a reverse proxy (see `docs/deployment.md`,
  `docker-compose.yml`'s optional Caddy profile).
