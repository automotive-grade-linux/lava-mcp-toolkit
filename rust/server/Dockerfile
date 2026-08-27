# SPDX-License-Identifier: Apache-2.0
# Copyright 2026 lava-toolkit contributors
#
# Multi-stage build: compile with the full Rust toolchain, ship a minimal
# runtime image. The runtime image needs `curl` + CA certificates because
# lava_client.rs shells out to curl for TLS'd calls to the LAVA instance
# (see ../../docs/architecture.md for why curl-subprocess instead of a Rust
# TLS crate).

FROM rust:1-slim-bookworm AS builder
WORKDIR /build
COPY Cargo.toml Cargo.lock ./
COPY src ./src
RUN cargo build --release

FROM debian:bookworm-slim
RUN apt-get update \
    && apt-get install -y --no-install-recommends curl ca-certificates \
    && rm -rf /var/lib/apt/lists/*

RUN useradd --system --no-create-home --shell /usr/sbin/nologin lava-mcp
COPY --from=builder /build/target/release/lava-mcp-server /usr/local/bin/lava-mcp-server

USER lava-mcp
WORKDIR /

EXPOSE 8787
ENV LAVA_MCP_ADDR=0.0.0.0:8787
ENV LAVA_MCP_USERS_FILE=/config/users.json

HEALTHCHECK --interval=30s --timeout=3s --start-period=5s --retries=3 \
    CMD curl -f http://127.0.0.1:8787/healthz || exit 1

ENTRYPOINT ["/usr/local/bin/lava-mcp-server"]
