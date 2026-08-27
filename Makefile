# SPDX-License-Identifier: Apache-2.0
# Copyright 2026 lava-toolkit contributors
#
# Top-level convenience Makefile. Delegates to each language's own build
# system (go build / cargo / make / python3 -m py_compile) -- it does not
# reimplement any of them. If a language's compiler/toolchain isn't
# installed, that language is skipped with a printed message rather than
# failing the whole `make build`/`make test` run.
#
# Targets:
#   make            same as `make help`
#   make build      build everything whose toolchain is available
#   make test       test everything whose toolchain is available
#   make clean      remove build artifacts from all four languages
#   make container-build   docker compose build
#   make container-run     docker compose up -d
#   make container-tls     docker compose --profile tls up -d
#   make container-down    docker compose down
#
# Per-language targets also exist (build-go, test-go, build-python,
# test-python, build-rust, test-rust, build-cpp, test-cpp) if you only
# want one.
#
# Known limitation: `cargo build`/`make` (C++) need to execute files from
# the directory they build in. If this repo is checked out onto a
# filesystem that doesn't support that (some FUSE/network mounts), those
# two languages' builds will fail with a permission error that has nothing
# to do with this Makefile -- see docs/troubleshooting.md.

.PHONY: help all build test clean \
        build-go build-python build-rust build-cpp \
        test-go test-python test-rust test-cpp \
        container-build container-run container-tls container-down container-logs

help:
	@echo "lava-toolkit top-level Makefile"
	@echo ""
	@echo "  make build            build all languages (skips any whose toolchain is missing)"
	@echo "  make test             run all test suites (same skip behavior)"
	@echo "  make clean            remove build artifacts from all four languages"
	@echo ""
	@echo "  make build-go / test-go"
	@echo "  make build-python / test-python"
	@echo "  make build-rust / test-rust"
	@echo "  make build-cpp / test-cpp"
	@echo ""
	@echo "  make container-build  docker compose build (rust/server image)"
	@echo "  make container-run    docker compose up -d (plain HTTP, loopback only)"
	@echo "  make container-tls    docker compose --profile tls up -d (+ automatic HTTPS)"
	@echo "  make container-down   docker compose down"
	@echo "  make container-logs   docker compose logs -f"
	@echo ""
	@echo "See docs/deployment.md and docs/docker.md for more."

all: build

build: build-go build-python build-rust build-cpp
	@echo ""
	@echo "==> build: done (see above for anything skipped due to a missing toolchain)"

test: test-go test-python test-rust test-cpp
	@echo ""
	@echo "==> test: done (see above for anything skipped due to a missing toolchain)"

# --- Go ---

build-go:
	@echo "==> Go"
	@if command -v go >/dev/null 2>&1; then \
		echo "    go: $$(go version)"; \
		( cd go/stdio  && go build -o lava-mcp-stdio  . ) && echo "    built go/stdio/lava-mcp-stdio"; \
		( cd go/server && go build -o lava-mcp-server . ) && echo "    built go/server/lava-mcp-server"; \
	else \
		echo "    SKIP: 'go' compiler not found on PATH."; \
		echo "    Install from https://go.dev/dl/ to build go/stdio and go/server."; \
	fi

test-go:
	@echo "==> Go tests"
	@if command -v go >/dev/null 2>&1; then \
		( cd go/stdio  && go test ./... ) ; \
		( cd go/server && go test ./... ) ; \
	else \
		echo "    SKIP: 'go' compiler not found on PATH."; \
	fi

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

# --- C++ ---

build-cpp:
	@echo "==> C++"
	@if command -v g++ >/dev/null 2>&1 || command -v c++ >/dev/null 2>&1; then \
		echo "    compiler: $$( (command -v g++ || command -v c++) )"; \
		( cd cpp/stdio  && $(MAKE) --no-print-directory ) ; \
		( cd cpp/server && $(MAKE) --no-print-directory ) ; \
	else \
		echo "    SKIP: no C++17 compiler (g++ or c++) found on PATH."; \
		echo "    Install g++/clang++ plus nlohmann-json3-dev to build cpp/stdio and cpp/server."; \
	fi

test-cpp:
	@echo "==> C++ tests"
	@if command -v g++ >/dev/null 2>&1 || command -v c++ >/dev/null 2>&1; then \
		( cd cpp/stdio  && $(MAKE) --no-print-directory test ) ; \
		( cd cpp/server && $(MAKE) --no-print-directory test ) ; \
	else \
		echo "    SKIP: no C++17 compiler (g++ or c++) found on PATH."; \
	fi

# --- clean ---

clean:
	@echo "==> Cleaning build artifacts"
	-rm -f go/stdio/lava-mcp-stdio go/server/lava-mcp-server
	-find . -name __pycache__ -type d -exec rm -rf {} + 2>/dev/null || true
	-find . -name "*.pyc" -delete 2>/dev/null || true
	-rm -rf rust/stdio/target rust/server/target
	-( cd cpp/stdio  && $(MAKE) --no-print-directory clean ) 2>/dev/null || true
	-( cd cpp/server && $(MAKE) --no-print-directory clean ) 2>/dev/null || true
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
