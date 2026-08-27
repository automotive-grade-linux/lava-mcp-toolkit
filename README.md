# lava-toolkit

Tools for driving a [LAVA](https://docs.lavasoftware.org/lava/) instance
(e.g. `lava.automotivelinux.org`) from an LLM agent, a CI script, or a
terminal — without ever putting a LAVA credential in the agent's context.

CI/release status: see `docs/ci-cd.md` for how the pipeline works (short
version: every PR is built+tested in all four languages before it can
merge; releases are cut by pushing a `v*.*.*` tag and require a human
approval click before anything is actually published).

## Start here

**Read `lava-skill.md` first.** It's the API reference (endpoints, auth, job
definitions, error conventions) and explains the three ways to reach LAVA
that this repo provides:

1. **MCP servers** — `go/`, `python/`, `rust/`, `cpp/`, each with a `stdio`
   (single local identity) and `server` (multi-user HTTP) variant. All four
   languages implement the identical tool set; pick based on what's easiest
   to build/deploy in your environment.
2. **`lavacli`** — config example in `scripts/lavacli.yaml.example`.
3. **Direct `curl`** — helper scripts in `scripts/`.

## Layout

```
lava-toolkit/
├── .github/workflows/       CI (every PR) + Release (tag-triggered, gated on human approval)
├── .github/CODEOWNERS, pull_request_template.md
├── Makefile                 make build / make test / make container-run (all languages, all in one)
├── LICENSE, NOTICE          Apache-2.0; see docs/licensing.md for the audit
├── SECURITY.md              vulnerability reporting
├── CONTRIBUTING.md          how to propose changes, test requirements
├── CHANGELOG.md             release history
├── docker-compose.yml       run rust/server in a container, optional automatic HTTPS
├── .env.example             the above's secrets/config (RELOAD_TOKEN, DOMAIN, EMAIL)
├── deploy/caddy/Caddyfile   TLS-termination reverse-proxy config (see docs/docker.md)
├── config/                  bind-mounted into the container; users.example.json here
├── sbom/                    CycloneDX software bill of materials, per language
├── lava-skill.md            LAVA API reference + how to use each access method
├── docs/
│   ├── architecture.md      how the pieces fit together, and why curl-subprocess in Rust/C++
│   ├── deployment.md        which language/variant to pick, systemd/nginx examples
│   ├── docker.md            container setup walkthrough (Caddy vs nginx+certbot, hot reload)
│   ├── ci-cd.md             CI pipeline + tag-based release process, explained in full
│   ├── testing.md           what's tested, how, and how to add more
│   ├── security.md          token handling, threat model, subprocess-argv safety
│   ├── licensing.md         Apache-2.0 audit findings
│   ├── cra-compliance.md    EU Cyber Resilience Act artifact mapping (not legal advice)
│   └── troubleshooting.md   build/runtime/LAVA-side problems and fixes
├── templates/                ready-to-fill job + test-definition YAML, plus examples/
├── scripts/                  lava-env.sh / lava-submit.sh / lava-poll.sh / lavacli.yaml.example / github-setup.sh
├── go/{stdio,server}/         MCP server, Go      — 25 tests
├── python/{stdio,server}/     MCP server, Python  — 32 tests
├── rust/{stdio,server}/       MCP server, Rust    — 59 tests (45 in server: includes hot-reload)
└── cpp/{stdio,server}/        MCP server, C++     — 36 tests
```

159 tests total across the four languages (152 original + 7 for the Rust
server's hot-reload endpoint), each including at least one real integration
test (real socket / real HTTP client-server pair), not just mocked unit
tests. See `docs/testing.md` for the breakdown and philosophy.

## Running it in Docker

```
cp .env.example .env            # set RELOAD_TOKEN
cp config/users.example.json config/users.json   # fill in real tokens, chmod 600
make container-run              # or: docker compose up -d (plain HTTP, loopback only)
make container-tls              # or: docker compose --profile tls up -d (+ automatic HTTPS)
```
Full walkthrough, including why Caddy was picked over nginx+certbot and how
to hot-reload `users.json` without restarting: `docs/docker.md`.

## Fastest path to running something

**One command to build/test everything you have a toolchain for:**
```
make build   # builds Go/Python/Rust/C++, skipping (with a message) any missing compiler
make test    # same, but runs each language's test suite
make help    # full list of targets, including per-language ones
```

**Local, one person, Python (no compile step):**
```
cd python/stdio
LAVA_URL=https://lava.automotivelinux.org LAVA_TOKEN=<token> python3 main.py
# register with your MCP client per python/stdio/README.md
```

**Shared server, several people, Go (single static-ish binary):**
```
cd go/server
cp users.example.json users.json   # fill in real tokens, chmod 600
go build -o lava-mcp-server .
LAVA_MCP_USERS_FILE=users.json ./lava-mcp-server
```

**No MCP client at all, just a terminal:**
```
mkdir -p ~/.config/lava
echo "https://lava.automotivelinux.org" > ~/.config/lava/url
echo "<token>" > ~/.config/lava/token && chmod 600 ~/.config/lava/token
scripts/lava-submit.sh templates/job-qemu-agl.yaml
```

Each folder's own `README.md` has full build/test/run instructions —
`docs/deployment.md` has the decision table for which language/variant fits
your situation.

## License / attribution

Apache-2.0 — see `LICENSE` and `NOTICE`. `docs/licensing.md` documents the
audit behind that choice (no copyleft code or dependencies anywhere in this
repo). `docs/cra-compliance.md` maps this repo's artifacts to EU Cyber
Resilience Act essential requirements for anyone who needs that for a
downstream commercial deployment — it's an engineering aid, not a legal
certification.

This toolkit targets the Automotive Grade Linux LAVA instance and its
`qa-testdefinitions` conventions, but nothing here is AGL-specific at the
protocol level — point `LAVA_URL` at any LAVA instance and it works the same.
