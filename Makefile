# SPDX-License-Identifier: Apache-2.0
# Copyright 2026 lava-toolkit contributors
#
# Top-level convenience Makefile. Delegates to each language's own build
# system (cargo / python3 -m py_compile) -- it does not
# reimplement any of them. If a language's compiler/toolchain isn't
# installed, that language is skipped with a printed message rather than
# failing the whole `make build`/`make test` run.
#
# Targets:
#   make            same as `make help`
#   make build      build everything whose toolchain is available
#   make test       test everything whose toolchain is available
#   make clean      remove build artifacts from both languages
#   make container-build   docker compose build
#   make container-run     docker compose up -d
#   make container-tls     docker compose --profile tls up -d
#   make container-down    docker compose down
#
# Per-language targets also exist (build-python, test-python, build-rust,
# test-rust) if you only want one. Go and C++ live in .ATTIC/ and are not
# built here.
#
# Known limitation: `cargo build` needs to execute files from the
# directory it builds in. If this repo is checked out onto a filesystem
# that doesn't support that (some FUSE/network mounts), the Rust build
# will fail with a permission error that has nothing to do with this
# Makefile -- see docs/troubleshooting.md.

.PHONY: help all build test clean \
        build-python build-rust \
        test-python test-rust \
        container-build container-run container-tls container-down container-logs

help:
	@echo "lava-toolkit top-level Makefile"
	@echo ""
	@echo "  make build            build all languages (skips any whose toolchain is missing)"
	@echo "  make test             run all test suites (same skip behavior)"
	@echo "  make clean            remove build artifacts from both languages"
	@echo ""
	@echo "  make build-python / test-python"
	@echo "  make build-rust / test-rust"
	@echo ""
	@echo "  make container-build  docker compose build (rust/server image)"
	@echo "  make container-run    docker compose up -d (plain HTTP, loopback only)"
	@echo "  make container-tls    docker compose --profile tls up -d (+ automatic HTTPS)"
	@echo "  make container-down   docker compose down"
	@echo "  make container-logs   docker compose logs -f"
	@echo ""
	@echo "See docs/deployment.md and docs/docker.md for more."

all: build

build: build-python build-rust
	@echo ""
	@echo "==> build: done (see above for anything skipped due to a missing toolchain)"

test: test-python test-rust
	@echo ""
	@echo "==> test: done (see above for anything skipped due to a missing toolchain)"

# --- Python (no compilation step; "build" = syntax-check) ---

build-python:
	@echo "==> Python"
	@if command -v python3 >/dev/null 2>&1; then \
		echo "    python3: $$(python3 --version)"; \
		( cd python/stdio  && python3 -m py_compile *.py ) && echo "    syntax-checked python/stdio"; \
		( cd python/server && python3 -m py_compile *.py ) && echo "    syntax-checked python/server"; \
	else \
		echo "    SKIP: 'python3' not found on PATH."; \
		echo "    Install Python 3.10+ to run python/stdio and python/server."; \
	fi

test-python:
	@echo "==> Python tests"
	@if command -v python3 >/dev/null 2>&1; then \
		( cd python/stdio  && python3 -m unittest discover -v ) ; \
		( cd python/server && python3 -m unittest discover -v ) ; \
	else \
		echo "    SKIP: 'python3' not found on PATH."; \
	fi

# --- Rust ---

build-rust:
	@echo "==> Rust"
	@if command -v cargo >/dev/null 2>&1; then \
		echo "    cargo: $$(cargo --version)"; \
		( cd rust/stdio  && cargo build --release ) ; \
		( cd rust/server && cargo build --release ) ; \
	else \
		echo "    SKIP: 'cargo' not found on PATH."; \
		echo "    Install from https://rustup.rs/ to build rust/stdio and rust/server."; \
	fi

test-rust:
	@echo "==> Rust tests"
	@if command -v cargo >/dev/null 2>&1; then \
		( cd rust/stdio  && cargo test ) ; \
		( cd rust/server && cargo test ) ; \
	else \
		echo "    SKIP: 'cargo' not found on PATH."; \
	fi

# --- clean ---

clean:
	@echo "==> Cleaning build artifacts"
	-find . -name __pycache__ -type d -exec rm -rf {} + 2>/dev/null || true
	-find . -name "*.pyc" -delete 2>/dev/null || true
	-rm -rf rust/stdio/target rust/server/target
	@echo "    done"

# --- Docker (delegates to docker-compose.yml; see docs/docker.md) ---

container-build:
	@if command -v docker >/dev/null 2>&1; then \
		docker compose build; \
	else \
		echo "SKIP: 'docker' not found on PATH. See https://docs.docker.com/get-docker/"; \
	fi

container-run:
	@if command -v docker >/dev/null 2>&1; then \
		docker compose up -d; \
		echo "lava-mcp-server: http://127.0.0.1:8787 (see docs/docker.md)"; \
	else \
		echo "SKIP: 'docker' not found on PATH. See https://docs.docker.com/get-docker/"; \
	fi

container-tls:
	@if command -v docker >/dev/null 2>&1; then \
		docker compose --profile tls up -d; \
	else \
		echo "SKIP: 'docker' not found on PATH. See https://docs.docker.com/get-docker/"; \
	fi

container-down:
	@if command -v docker >/dev/null 2>&1; then \
		docker compose down; \
	else \
		echo "SKIP: 'docker' not found on PATH."; \
	fi

container-logs:
	@if command -v docker >/dev/null 2>&1; then \
		docker compose logs -f; \
	else \
		echo "SKIP: 'docker' not found on PATH."; \
	fi
