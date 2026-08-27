# Contributing

Thanks for considering a contribution. This project spans four language
implementations of the same protocol — the goal of any change is to keep
them behaviorally identical unless there's a documented, deliberate reason
for one to differ (see `docs/architecture.md` for the reasons that already
exist, e.g. curl-subprocess in Rust/C++).

## Before you start

- Check `docs/architecture.md` and `docs/testing.md` first — they explain
  *why* things are built the way they are, which saves you from proposing a
  change that was already considered and rejected for a stated reason (e.g.
  "just add reqwest to Rust" — see `rust/stdio/README.md`'s note on why
  that wasn't done on this toolchain).
- One logical change per PR. A new MCP tool, a bugfix, and a doc typo fix
  are three PRs, not one.

## Test requirements (this project follows TDD)

Every change to the MCP servers needs tests, following the existing pattern
in each language (see `docs/testing.md` for the full breakdown of what's
unit-tested vs. integration-tested):

1. **Bug fixes**: add a test that fails before your fix and passes after.
2. **New MCP tools**: at minimum — (a) a test for the "missing required
   argument" error path if applicable, (b) a test that it appears in
   `tools/list`, (c) if it constructs a URL/query/body, a test asserting
   that shape against a mock backend (never against a real LAVA instance).
3. **New server-side routes** (like `/admin/reload`): a test for the
   disabled-by-default state, a test for wrong-credential rejection, and one
   real integration test (real socket / real HTTP client, per that
   language's existing pattern) exercising the happy path end to end.

Before opening a PR, run the full suite for whatever you touched:

```
# Go
cd go/stdio && go test ./... -v && cd ../server && go test ./... -v

# Python
cd python/stdio && python3 -m unittest discover -v && cd ../server && python3 -m unittest discover -v

# Rust (note: build on local disk, not a FUSE/network mount -- see docs/troubleshooting.md)
cd rust/stdio && cargo test && cd ../server && cargo test

# C++
cd cpp/stdio && make test && cd ../server && make test
```

If you touch `docker-compose.yml`, `Caddyfile`, or the Dockerfile, at least
run `docker compose config` to catch syntax errors, and ideally
`docker compose up -d` / `--profile tls up -d` against a real (even if
throwaway) domain if the change affects the TLS path.

## Licensing

All contributions are accepted under this project's license, Apache-2.0
(see `LICENSE`). Add an `SPDX-License-Identifier: Apache-2.0` header (plus a
copyright line) to any new source file — `scripts/add-spdx-headers.py` can
do this for you across a whole tree; run it and check the diff rather than
hand-copying headers.

## Style, per language

- **Go**: `gofmt -w` and `go vet ./...` before committing; no linter config
  beyond that.
- **Python**: stdlib only, no new third-party runtime dependencies without a
  strong reason (and if there is one, update `sbom/python.cdx.json`).
- **Rust**: `cargo fmt` is not currently enforced in CI (there is no CI yet)
  but please run it anyway; keep new dependencies to build-time-only crates
  unless you have a concrete reason otherwise, and update
  `sbom/rust.cdx.json` if you add one.
- **C++**: C++17, no new dependencies beyond `nlohmann-json` without
  discussing it first (adding a second header-only library is fine; adding
  a heavyweight framework is the kind of thing that needs a design
  conversation, since it changes the "just a compiler + one header"
  installation story documented in `cpp/stdio/README.md`).

## Documentation

If your change affects behavior described in `lava-skill.md`, `docs/`, or
any language's `README.md`, update that doc in the same PR — this project
treats stale docs as a bug, not a follow-up task.
