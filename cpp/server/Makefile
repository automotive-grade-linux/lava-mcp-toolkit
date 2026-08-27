# SPDX-License-Identifier: Apache-2.0
# Copyright 2026 lava-toolkit contributors

# lava-mcp-server (C++)
#
# Requires: g++ (C++17), nlohmann-json3-dev, POSIX sockets (Linux/macOS),
# and the `curl` binary on PATH at runtime.
#
#   Debian/Ubuntu: apt install g++ nlohmann-json3-dev
#   Fedora:        dnf install gcc-c++ json-devel
#   macOS:         brew install nlohmann-json

CXX      ?= g++
CXXFLAGS ?= -std=c++17 -O2 -Wall -Wextra -pthread
SRC      := src/lava_client.cpp src/tools.cpp src/users.cpp src/http.cpp src/rpc.cpp src/handler.cpp
MAIN     := src/main.cpp
TESTSRC  := tests/test_main.cpp

.PHONY: all test clean

all: lava-mcp-server

lava-mcp-server: $(MAIN) $(SRC)
	$(CXX) $(CXXFLAGS) -Isrc $^ -o $@

test: lava-mcp-server-tests
	./lava-mcp-server-tests

lava-mcp-server-tests: $(TESTSRC) $(SRC)
	$(CXX) $(CXXFLAGS) -Isrc -Itests $^ -o $@

clean:
	rm -f lava-mcp-server lava-mcp-server-tests
