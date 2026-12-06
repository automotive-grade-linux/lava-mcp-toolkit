# CRA compliance notes

## Not legal advice, not a certification

This document explains which artifacts and practices in this repository
support alignment with the EU Cyber Resilience Act (Regulation (EU)
2024/2847, "CRA") — it is an engineering-level self-assessment aid, **not**
a legal opinion, and does not constitute a conformity assessment. If this
toolkit will be placed on the EU market as (part of) a commercial product
with digital elements, get your own legal/compliance function to do the
actual conformity assessment; this document is meant to make that exercise
faster, not replace it.

One thing worth knowing up front: CRA's obligations are primarily aimed at
**manufacturers** placing products on the market commercially. Purely
non-commercial open-source stewardship has narrower obligations under the
Act (see CRA Recital 18/Article 2(4) territory) — but the moment this
toolkit is bundled into something sold commercially, full manufacturer
obligations apply to *that* product, and the artifacts below are what you'd
hand to whoever is doing that assessment.

## Mapping: CRA essential requirements → what exists here

CRA Annex I sets essential cybersecurity requirements. Below is a
non-exhaustive mapping of the ones most relevant to a project like this one,
to what's actually in this repo — not a claim of full Annex I coverage.

| Annex I theme | What's here |
|---|---|
| Secure by default | No default credentials anywhere. The `server` variants require an explicit `users.json` with real tokens (no built-in fallback identity). `/admin/reload` (both servers) is disabled unless `LAVA_MCP_RELOAD_TOKEN` is explicitly set, and looks like a 404 when it's off. Neither `server` implementation binds anything but `127.0.0.1` unless the operator changes `LAVA_MCP_ADDR` themselves. |
| No known exploitable vulnerabilities at release | Dependency surface is deliberately tiny (`sbom/`): zero third-party runtime deps in Python; in Rust, `serde_json` and `ureq` (rustls) plus their transitive crates, statically linked (licenses audited, see `docs/licensing.md`; SBOM regeneration still pending after the switch to `ureq`). `docs/licensing.md` documents the license/dependency audit performed. There is no automated dependency-vulnerability scanning wired into CI yet — see "Gaps" below. |
| Protection of confidentiality (data) | LAVA tokens: never logged, never echoed in a tool result (`lava_whoami` is tested, in both languages, to return only `{mcp_name, lava_url}`). `scripts/lava-env.sh` warns on loose file permissions without ever printing the secret itself. See `docs/security.md` for the full threat model. |
| Integrity | The Rust client sends requests in-process (`ureq` + rustls); there is no subprocess and no shell, so user-controlled job IDs/hostnames/paths cannot reach a shell, and the LAVA token never appears in a process argument list (`ps`). Redirects are not followed, so the token cannot be forwarded to another host. |
| Availability / resilience to attack | A malformed `users.json` edit fails `/admin/reload` (both servers) with a 500 and **leaves the previous mapping active** — tested explicitly (`admin_reload_bad_edit_keeps_previous_mapping_and_does_not_crash`). Neither implementation crashes on malformed *client* input either — every JSON-RPC/HTTP parse failure returns a structured error, never a panic (Rust `handle_rpc`/`handler::handle`, Python equivalents) — though this hasn't been fuzz-tested, see "Gaps." |
| Minimize attack surface | `stdio` variants have no network surface at all (they only speak to their own client over stdin/stdout). `server` variants expose exactly two/three routes (`/healthz`, `/mcp`, optionally `/admin/reload`) — no admin UI, no unrelated endpoints. |
| Vulnerability handling process | `SECURITY.md` — scope, reporting channel, response expectations. |
| Security updates | `CHANGELOG.md` tracks releases. Docker users get updates via `docker compose build --pull && docker compose up -d` (rebuilds against the latest `rust:1-slim-bookworm`/`debian:bookworm-slim` base images, which carry their own upstream security patches). Releases are tag-triggered and human-approved (`docs/ci-cd.md`), but there is no automated update-notification or dependency-update bot — see "Gaps." |
| Documentation for the user | `README.md`, `lava-skill.md`, and everything under `docs/` — intended purpose, configuration, and secure deployment (`docs/deployment.md`) are all documented, not left as an exercise for the integrator. |
| SBOM | `sbom/*.cdx.json` (CycloneDX 1.5) per language, `NOTICE` for human-readable attribution. Container-image-level SBOM (OS packages inside the built Docker image) is *not* generated automatically — `sbom/README.md` explains how to generate one with `syft` if you need it for a real conformity file. |

## Gaps (known, not hidden)

Being direct about what CRA-minded reviewers will ask for that isn't here
yet, rather than implying full coverage:

- **No dependency-vulnerability scanning.** CI (`.github/workflows/ci.yml`)
  runs all 120 tests (see `docs/testing.md`) on every PR, but nothing
  checks dependencies for known vulnerabilities
  (Dependabot/Renovate/`cargo audit`/`pip-audit` equivalents).
- **No signed releases / provenance attestation** (e.g. Sigstore/SLSA) for
  the Docker images or binaries.
- **No fuzz testing** of the JSON-RPC/HTTP parsing paths, despite them being
  the most exposed surface in the `server` variants.
- **No formal end-of-life/support-window policy** beyond what `SECURITY.md`
  states ("best effort") — a commercial manufacturer using this would need
  to define and publish their own support period per CRA Article 13.
- **Container image SBOM** (OS-package level, inside the built Docker
  image) isn't generated as part of the build — see `sbom/README.md`.

If you're doing a real conformity assessment, treat this list as your
starting backlog, not as this document trying to talk you out of doing one.

## Practical checklist for someone deploying this commercially

1. Read `docs/security.md` and `docs/deployment.md`, actually put TLS in
   front per those docs (neither `server` implementation
   terminates TLS itself).
2. Set a real `LAVA_MCP_RELOAD_TOKEN` (or leave it unset if you don't need
   hot-reload — don't set it to something guessable).
3. Run `syft` or equivalent against your actual built container image and
   keep that SBOM alongside `sbom/` for your records.
4. Decide and publish your own support/EOL window; `SECURITY.md`'s
   "best effort" language is a placeholder for a community project, not
   something to inherit verbatim into a commercial support contract.
5. Wire up dependency-vulnerability scanning against `Cargo.lock` (Rust) and
   the `ureq`/`rustls` versions your build pulls (see `Cargo.lock`) before
   calling this "no known exploitable vulnerabilities."
