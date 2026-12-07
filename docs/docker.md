# Docker setup

Runs the Rust `server` variant (multi-tenant HTTP MCP server) in a
container, with an optional second container for automatic HTTPS. Designed
to be copy-paste simple.

## Layout

Reverse-proxy config lives under `deploy/caddy/` rather than the repo root —
`docker-compose.yml` and `.env.example` stay at the top level (that's where
`docker compose` looks for them by default), but the Caddy-specific
`Caddyfile` is infrastructure config, not something you look at day to day,
so it's grouped under `deploy/` alongside any future alternative (e.g. an
nginx config, if someone adds that profile later). `config/` stays reserved
for the MCP server's own application data (`users.json`) — the two
directories intentionally don't mix "who's allowed to call the server" with
"how traffic reaches the server."

## Why Caddy, not nginx+certbot

Both were considered. **Caddy was chosen for being simpler *and* safer**:

- **Simpler**: one container, automatic Let's Encrypt certificate issuance
  and renewal built in — point it at a domain + email and it just works.
  nginx+certbot needs a second container (or a cron job) just for
  certificate issuance/renewal, a webroot or DNS-challenge dance to prove
  domain ownership, and a reload trigger so nginx picks up the renewed
  cert. That's several more moving parts for the same outcome.
- **Safer**: Caddy is a memory-safe Go binary, defaults to modern TLS and
  HSTS without extra configuration, and has a smaller attack surface simply
  by doing less (no separate certbot process with its own permissions to
  reason about).

The trade-off: Caddy is less configurable than nginx for exotic reverse-proxy
setups. This toolkit's proxying need is trivial (one domain, one backend),
so that trade-off doesn't cost anything here.

## Prerequisites

- Docker + Docker Compose v2 (`docker compose`, not the old `docker-compose`).
- For the optional TLS profile: a real DNS domain already pointing at this
  host's public IP, and ports 80+443 reachable from the internet (both
  needed for Let's Encrypt's HTTP-01 challenge).

## Quick start (plain HTTP, localhost only)

```
cp .env.example .env
# edit .env: set RELOAD_TOKEN to something random, e.g.:
#   openssl rand -hex 32

cp config/users.example.json config/users.json
# edit config/users.json with real MCP-token -> LAVA-user mappings
chmod 600 config/users.json

docker compose up -d
curl http://127.0.0.1:8787/healthz
```

The server is now reachable at `http://127.0.0.1:8787` — loopback only, not
published to the network. Fine for local development or when you already
have your own reverse proxy/VPN in front.

## Quick start (with automatic HTTPS)

Same as above, plus in `.env` set `DOMAIN` to a real domain already pointing
at this host, and `EMAIL` to a real address (Let's Encrypt uses it for
expiry notices, not for anything user-facing):

```
docker compose --profile tls up -d
curl https://your-domain.example.org/healthz
```

First startup will take a few seconds longer while Caddy completes the ACME
challenge and obtains the certificate — watch `docker compose logs -f caddy`
if you want to see it happen. Renewal is fully automatic; there's nothing to
schedule yourself.

Note: `/admin/*` is blocked at the Caddy layer (see `deploy/caddy/Caddyfile`) as defense
in depth — the reload endpoint is meant to be reached over the internal
Docker network or via the loopback-only port, never through the public
domain, even though the server's own token check would also reject an
unauthorized caller.

## Adding or removing an MCP user (no restart)

`RELOAD_TOKEN` in `.env` is passed to the container as
`LAVA_MCP_RELOAD_TOKEN` by `docker-compose.yml`; that is the variable the
Rust server reads (the Python server reads the same variable).

```
# edit config/users.json to add/remove/change an entry
curl -X POST -H "Authorization: Bearer $RELOAD_TOKEN" http://127.0.0.1:8787/admin/reload
# {"reloaded":true,"user_count":4}
```

If you enabled the TLS profile and the loopback port isn't published on
this host for some reason, reach the reload endpoint from inside the
Docker network instead:
```
docker compose exec caddy wget -qO- --method=POST \
    --header="Authorization: Bearer $RELOAD_TOKEN" \
    http://lava-mcp-server:8787/admin/reload
```

If your edit to `users.json` was malformed (missing field, broken JSON),
the reload call returns `500` and the **previous mapping stays active** —
nothing crashes, no existing user gets dropped. Fix the file and retry.

## Updating

```
docker compose build --pull --no-cache lava-mcp-server
docker compose up -d
```
`--pull` refreshes the `rust:1-slim-bookworm` and `debian:bookworm-slim`
base images too, picking up their upstream security patches, not just a
rebuild of unchanged application code.

## Logs

```
docker compose logs -f lava-mcp-server
docker compose logs -f caddy   # only if the tls profile is running
```
Every MCP tool call is logged as `call user=<mcp_name> tool=<tool_name>` —
keyed by the MCP identity, never the LAVA token (see `docs/security.md`).

## Stopping / removing

```
docker compose down            # stop, keep the caddy_data/caddy_config volumes (certs)
docker compose down -v         # also remove those volumes -- you'll re-issue a cert next start
```

## Troubleshooting

See `docs/troubleshooting.md`'s general section, plus:

- **Caddy never gets a certificate.** Confirm `DOMAIN` actually resolves to
  this host (`dig +short $DOMAIN`) and that ports 80/443 aren't blocked by a
  firewall/security group in front of this host — both are required for the
  HTTP-01 challenge, not just 443.
- **`RELOAD_TOKEN`/`DOMAIN`/`EMAIL` "variable is not set" error from
  `docker compose`.** You haven't created `.env` yet, or a required variable
  is missing/empty in it — `docker-compose.yml` deliberately fails fast
  (`${VAR:?message}` syntax) rather than silently starting with an empty
  secret.
