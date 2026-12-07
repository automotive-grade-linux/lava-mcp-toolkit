# SPDX-License-Identifier: Apache-2.0
# Copyright 2026 lava-toolkit contributors
#
# Multi-stage build: compile with the full Rust toolchain, ship a minimal
# runtime image. No curl and no CA package are needed: lava_client.rs uses
# ureq + rustls, which bundles its trust roots (webpki-roots). The
# HEALTHCHECK uses bash's /dev/tcp instead of curl.

FROM rust:1-slim-bookworm AS builder
WORKDIR /build
COPY Cargo.toml Cargo.lock ./
COPY src ./src
RUN cargo build --release

FROM debian:bookworm-slim
RUN useradd --system --no-create-home --shell /usr/sbin/nologin lava-mcp
COPY --from=builder /build/target/release/lava-mcp-server /usr/local/bin/lava-mcp-server

USER lava-mcp
WORKDIR /

EXPOSE 8787
ENV LAVA_MCP_ADDR=0.0.0.0:8787
ENV LAVA_MCP_USERS_FILE=/config/users.json

HEALTHCHECK --interval=30s --timeout=3s --start-period=5s --retries=3 \
    CMD ["bash", "-c", "exec 3<>/dev/tcp/127.0.0.1/8787 && printf 'GET /healthz HTTP/1.0\\r\\n\\r\\n' >&3 && head -n1 <&3 | grep -q ' 200 '"]

ENTRYPOINT ["/usr/local/bin/lava-mcp-server"]
