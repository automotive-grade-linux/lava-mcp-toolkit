# sbom/

Machine-readable Software Bill of Materials, one per language
implementation, in [CycloneDX](https://cyclonedx.org/) JSON format
(spec version 1.5). These list **build-time** dependencies only — see
`NOTICE` and `docs/licensing.md` at the repo root for the same information
narratively, and `docs/architecture.md` for why `curl` is a *runtime*
dependency (invoked as a subprocess) rather than a linked component, so it
appears under `externalReferences` rather than `components`.

| File | Covers | Components |
|---|---|---|
| `go.cdx.json` | `go/stdio`, `go/server` | none — zero third-party deps |
| `python.cdx.json` | `python/stdio`, `python/server` | none — zero third-party deps |
| `rust.cdx.json` | `rust/stdio`, `rust/server` | `serde`, `serde_json` (both MIT OR Apache-2.0) |
| `cpp.cdx.json` | `cpp/stdio`, `cpp/server` | `nlohmann-json` (MIT) |

## Regenerating

These were hand-authored against the pinned versions in each language's
lockfile/package manager at the time of writing (`rust/*/Cargo.lock` for the
Rust one; the C++ one reflects whatever `nlohmann-json3-dev` version your
distro ships — pin a specific version yourself if you need
reproducibility beyond "whatever apt/brew gives you today").

If your dependency versions drift and you want to regenerate rather than
hand-edit:
- Rust: `cargo cyclonedx` (from the `cargo-cyclonedx` crate) can generate
  one from `Cargo.lock` directly.
- Go/Python: there's nothing to generate — no third-party deps — but if
  that ever changes, `cyclonedx-gomod` / `cyclonedx-py` are the standard
  tools.
- C++: no dependency manager here to introspect automatically (headers are
  installed via the OS package manager); update `cpp.cdx.json`'s version
  field by hand when you bump the required `nlohmann-json` version.

## Container image SBOMs

The Docker images built by `rust/server/Dockerfile` layer on top of
`rust:1-slim-bookworm` (build stage, discarded) and `debian:bookworm-slim`
(runtime) plus `caddy:2-alpine` (optional TLS profile). Those base images
carry their own OS-package-level SBOM concerns (glibc, apt packages, etc.)
that aren't captured here — if you need a full container SBOM for a CRA
conformity file, generate one against the *built image* with a tool like
`syft` (`syft lava-mcp-server:local -o cyclonedx-json`) rather than trying to
hand-maintain it alongside this repo's source-level SBOMs.
