# sbom/

Machine-readable Software Bill of Materials, one per language
implementation, in [CycloneDX](https://cyclonedx.org/) JSON format
(spec version 1.5). These list **build-time** dependencies only — see
`NOTICE` and `docs/licensing.md` at the repo root for the same information
narratively, and `docs/architecture.md` for why Rust uses an in-process HTTPS client.
The retired Go and C++ SBOMs live in `.ATTIC/sbom/`.

| File | Covers | Components |
|---|---|---|
| `python.cdx.json` | `python/stdio`, `python/server` | none — zero third-party deps |
| `rust.cdx.json` | `rust/stdio`, `rust/server` | 58 runtime crates (`serde_json`, `ureq`, `rustls`, `ring`, `webpki-roots`, ...), identical for both crates |

## Regenerating

These were hand-authored against the pinned versions in each language's
lockfile/package manager at the time of writing (`rust/*/Cargo.lock` for the
Rust one).

If your dependency versions drift and you want to regenerate rather than
hand-edit:
- Rust: `cargo install cargo-cyclonedx`, then in `rust/server`:
  `cargo cyclonedx --format json --spec-version 1.5`, and move the resulting
  `lava-mcp-server.cdx.json` to `sbom/rust.cdx.json`. `rust/stdio` has the
  identical dependency set (compare with the same command there).
- Python: there's nothing to generate — no third-party deps — but if
  that ever changes, `cyclonedx-py` is the standard tool.

## Container image SBOMs

The Docker images built by `rust/server/Dockerfile` layer on top of
`rust:1-slim-bookworm` (build stage, discarded) and `debian:bookworm-slim`
(runtime) plus `caddy:2-alpine` (optional TLS profile). Those base images
carry their own OS-package-level SBOM concerns (glibc, apt packages, etc.)
that aren't captured here — if you need a full container SBOM for a CRA
conformity file, generate one against the *built image* with a tool like
`syft` (`syft lava-mcp-server:local -o cyclonedx-json`) rather than trying to
hand-maintain it alongside this repo's source-level SBOMs.
