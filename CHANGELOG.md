# Changelog

All notable changes to this project are documented here. Format follows
[Keep a Changelog](https://keepachangelog.com/en/1.1.0/); versioning follows
[Semantic Versioning](https://semver.org/).

## [Unreleased]

### Added
- 24 tools, 32 in total in both languages: job definition, suites, results,
  metadata, queue, validation, resubmit and per-device failure statistics
  (`lava_jobs_stats`); device types, their template and health check;
  device dictionary; workers and their config; tags; `lava_system_info`.
  Write tools: set template, health check, dictionary, device and worker
  health. The REST body field names come from LAVA's `lava_rest_app`
  source; the write tools were not run against a live instance.
- Every tool carries MCP annotations (read-only or destructive), so a client
  can ask before a change. The servers send usage `instructions` and offer
  the prompts `devices_status` and `device_dictionaries_review`.
- Tool arguments given as numbers or booleans are accepted (Rust ignored
  them before). Path values are percent-encoded.

### Fixed
- `lava_list_jobs` filters `device_type` and `submitter` did nothing or
  failed on a real LAVA (`device_type` was ignored, `submitter` answered
  400): they now map to `requested_device_type` and `submitter__username`.

### Changed
- Tools are declared as one table (`tools.py`, `tools.rs`) instead of an
  if-chain; same table in both languages.
- `sbom/rust.cdx.json` regenerated with cargo-cyclonedx 0.5.10 (58 components,
  was 2). Smoke-tested both servers and the Rust stdio binary against the
  live lava.automotivelinux.org with read-only calls: identical results.
- Python and Rust servers are now feature-equal (checked by sending the same
  17 requests to both: identical status codes). Python gained
  `POST /admin/reload` (`LAVA_MCP_RELOAD_TOKEN`), 405 on wrong methods,
  400 on non-object JSON or a bad `Content-Length`, `WWW-Authenticate` on
  401, and a Rust-like client: no redirects (urllib would forward the
  `Authorization` header), 60 s timeout, 32 MiB response cap, token
  scrubbed from errors. Rust gained the per-call log line
  (`call user=... tool=...`) and auth-reject log that the docs already
  promised, and `WWW-Authenticate` on 401. Both servers now cap request
  bodies at 10 MiB (413), drop clients that stall 30 s on a read, and
  compare the reload token in constant time (Rust; Python uses
  `hmac.compare_digest`).
- Go and C++ ports moved to `.ATTIC/` (with their docs and SBOMs); they are
  no longer built, tested or released. Active languages: Python, Rust.
- Rust `stdio`/`server`: replaced the `curl` subprocess with an in-process
  `ureq` + rustls client, so the LAVA token never appears in a process
  argument list (`ps`). Redirects are no longer followed, requests time out
  after 60 s, response bodies are capped at 32 MiB, and TLS uses bundled CA
  roots instead of the system trust store.
- Fixed a test race in `rust/server` (`handler::tests::store_with` used one
  temp file per process, so parallel tests deleted each other's file).
- `rust/server` Docker image no longer installs `curl`; the health check
  uses bash `/dev/tcp`.
- Docs corrected: test counts; `lava_whoami` returns `mcp_name`;
  `lava-skill.md` examples match templates.

### Added
- `.github/workflows/ci.yml`: PR/push CI running every language's build +
  test suite, plus Docker/Caddy config validation, SPDX header checks, and
  template YAML validation.
- `.github/workflows/release.yml`: tag-triggered (`v*.*.*`) release
  pipeline that builds artifacts for all four languages, then gates actual
  publication (GitHub Release + GHCR image push) behind a required-human-
  reviewer GitHub Environment. See `docs/ci-cd.md` for the full explanation.
- `.github/CODEOWNERS`, `.github/pull_request_template.md`.
- `scripts/github-setup.sh`: one-time `gh`-CLI automation of the branch
  protection + environment settings the workflows above rely on.
- `--check` mode on `scripts/add-spdx-headers.py` (report-only, used by CI).
- `templates/job-generic-device.yaml` reworked to a true NBD-root boot
  pattern (`to: nbd`, `nbdroot`, `boot.commands: nbd`), genericized from a
  real working AGL Raspberry Pi 5 job. The previous TFTP+NFS-root content
  moved to `templates/job-generic-device-tftp-nfsroot.yaml` as the explicit
  alternative. `templates/job-qemu-agl.yaml` reworked to the real
  `tmpfs`+`lava-xnbd` deploy pattern. `templates/examples/` added with two
  verbatim known-good reference jobs (one bug found and fixed while
  preparing these: a job with two duplicate top-level `context:` keys,
  which YAML forbids and most parsers silently mis-handle by keeping only
  the last one).
- `deploy/caddy/Caddyfile` (moved from the repo root, where it didn't
  belong next to `LICENSE`/`README.md`).

## [0.1.0] - 2026-08-27

### Added
- Four language implementations (Go, Python, Rust, C++) of an MCP server
  exposing LAVA REST API access as tools, each with a `stdio` (single
  LAVA identity, local process) and `server` (multi-tenant HTTP, N MCP
  tokens → M LAVA identities via `users.json`) variant.
- `lava-skill.md`: LAVA API reference covering REST/XML-RPC surface, job
  definition and test-shell-definition authoring, and three access methods
  (MCP tool, `lavacli`, direct `curl`).
- `templates/`: ready-to-fill job and test-definition YAML templates.
- `scripts/`: `lava-env.sh` (token resolution from env or file),
  `lava-submit.sh`, `lava-poll.sh`, `lavacli.yaml.example`.
- `docs/`: architecture, deployment, testing, security, troubleshooting,
  licensing, and CRA-compliance notes.
- 152 automated tests across the four language implementations, each
  including at least one real socket/HTTP integration test (see
  `docs/testing.md`).
- Hot-reload support in `rust/server` via `POST /admin/reload`
  (disabled unless `LAVA_MCP_RELOAD_TOKEN` is set; a bad edit to
  `users.json` fails the reload without dropping the previous mapping or
  crashing the process).
- `docker-compose.yml` for `rust/server`, with an optional `tls` profile
  that adds a Caddy reverse proxy with automatic Let's Encrypt HTTPS.
- `LICENSE` (Apache-2.0), `NOTICE`, `SPDX-License-Identifier` headers across
  all source files, `sbom/` (CycloneDX JSON per language), `SECURITY.md`,
  `CONTRIBUTING.md`.

### Known limitations (tracked, not bugs)
- No hot-reload endpoint yet for the Go/Python/C++ `server` variants (only
  Rust, since that's the one wired to `docker-compose.yml`) — see
  `docs/architecture.md` if you want to port the pattern.
- Rust/C++ `server` variants: no HTTP keep-alive/pipelining, one thread per
  connection.
- No hot-reload of the reload token itself, or of `LAVA_MCP_ADDR` — those
  still require a restart.
