# Licensing

## Audit result: no contradiction found

All code in this toolkit (Python, Rust, shell scripts, Docker/Caddy
config) was written from scratch for this project. The audit checked for
three classes of problem and found none:

1. **Copied third-party source code.** None. Knowledge of the LAVA REST/XML-RPC
   API surface (endpoint names, job-definition schema, `qa-testdefinitions`
   conventions) came from LAVA's own public documentation and observed API
   behavior — *facts about an interface*, not copyrightable expression, and
   nothing was copy-pasted from LAVA's, lavacli's, or AGL's source trees.
2. **Copyleft (GPL/LGPL/AGPL) dependencies linked into the binaries.** None.
   - Python: zero third-party runtime dependencies.
   - Rust: `serde_json` and `ureq` (rustls) plus transitive crates, all
     fetched by cargo at build time and linked statically into the binary.
     Audited from `Cargo.lock` (71 crates, `cargo metadata`, Rust 1.100.1):
     MIT / Apache-2.0 (most), Unicode-3.0 (the ICU crates pulled in by
     `url`), ISC (`rustls-webpki`, `untrusted`), BSD-3-Clause (`subtle`),
     Unlicense OR MIT (`memchr`), Apache-2.0 AND ISC (`ring`), and
     CDLA-Permissive-2.0 (`webpki-roots`, the bundled CA certificates).
     No GPL/LGPL/AGPL/MPL. Re-run this check whenever `Cargo.lock` changes.
   - The retired Go and C++ ports (`.ATTIC/`) are not part of this audit.
   - `lavacli` is referenced in documentation as a third-party tool users may
     already have installed; no lavacli code is included in this repo.
3. **Contributor-asserted incompatible terms.** N/A — single author, no
   external contributions yet, no CLA/DCO history to reconcile.

Base container images used in `docker-compose.yml` (`rust:*-slim`,
`debian:bookworm-slim`, `caddy:2-alpine`) are pulled at build/run time, not
redistributed as part of this repository, and carry their own separate
licenses (Debian: mixed-but-predominantly-permissive/GPL for the OS itself,
which is unaffected by our Apache-2.0 code sitting on top of it; Caddy:
Apache-2.0).

**Conclusion:** licensing the toolkit's own code as **Apache-2.0** is clean.

## What was done as a result

- `LICENSE` — full Apache-2.0 text at the repo root.
- `NOTICE` — attribution file listing this project and its build-time
  dependencies' licenses (Apache-2.0 §4(d) recommends/requires carrying this
  forward in derivative distributions).
- `SPDX-License-Identifier: Apache-2.0` headers added to every source file
  (`.py`, `.rs`, `.sh`; the retired `.ATTIC/` sources keep theirs) and every functional config
  file that supports comments (`Makefile`, `go.mod`, `Cargo.toml`,
  `Dockerfile`, `docker-compose.yml`, `Caddyfile`). Not added to files with
  no comment syntax (`.json`) or generated/lock files (`Cargo.lock`) — both
  are standard SPDX-tooling exclusions since they aren't original expression
  in the copyrightable sense.

## If you redistribute or fork this

The copyright line used throughout (`Copyright 2026 lava-toolkit
contributors`) is a neutral placeholder. If your organization is the actual
author/maintainer (e.g. you're deploying this as an official AGL or Linux
Foundation artifact), update `LICENSE`, `NOTICE`, and the SPDX header
copyright lines to reflect that — Apache-2.0 doesn't require any particular
copyright holder, just an accurate one.

## Not legal advice

This is an engineering-level audit (did we copy GPL code, do our
dependencies' licenses permit this), not a legal opinion. If this toolkit
will be redistributed commercially or bundled into a larger regulated
product, have your own legal/compliance function review it — see also
`docs/cra-compliance.md` for the same caveat applied to EU Cyber Resilience
Act obligations.
